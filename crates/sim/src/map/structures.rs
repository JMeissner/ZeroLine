//! Structures: what the player builds in prep (sandbags, roadblocks, minefields). They
//! belong to the map, beside the destructibles. Written only by `map::build` (and by
//! `map::demolish`, which takes a structure down with the bridge it stands on).
//!
//! A fixed shape stands on a rectangle; a line on the cells of a straight line between two
//! cells, at any angle (`core::line`), as pieces that each hold a run of those cells.

use serde::{Deserialize, Serialize};
use slotmap::SlotMap;

use crate::content::StructureKind;
use crate::core::clock::Duration;
use crate::core::grid::{Cell, CellRect};
use crate::core::ids::{StructureDefId, StructureId, key_from_parts, key_parts};
use crate::core::line::line_cells;
use crate::core::math::Scalar;
use crate::forces::Side;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Structure {
    pub def: StructureDefId,
    pub side: Side,
    pub footprint: Footprint,
    pub state: StructureState,
}

/// The cells a structure stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Footprint {
    /// A fixed shape (a minefield): the whole rectangle.
    Rect(CellRect),
    /// A piece of a line drawn from `from` to `to`: the cells `first..=last` of that line
    /// (`line_cells`), so the pieces of one line meet without a gap and keep its direction.
    Line {
        from: Cell,
        to: Cell,
        first: u16,
        last: u16,
    },
}

impl Footprint {
    /// A whole line from `from` to `to`, as one piece.
    pub fn line(from: Cell, to: Cell) -> Footprint {
        let n = line_cells(from, to).len();
        Footprint::Line {
            from,
            to,
            first: 0,
            last: u16::try_from(n - 1).expect("lines are short"),
        }
    }

    /// The line along a row or a column of cells, one cell thick: from its top-left to its
    /// bottom-right cell.
    pub fn along(area: CellRect) -> Footprint {
        Footprint::line(area.min, area.max)
    }

    /// Its cells: a rectangle's row by row, a line's in order from its `from` end.
    pub fn cells(&self) -> Vec<Cell> {
        match *self {
            Footprint::Rect(area) => cells(area).collect(),
            Footprint::Line {
                from,
                to,
                first,
                last,
            } => {
                let all = line_cells(from, to);
                let (first, last) = (usize::from(first), usize::from(last).min(all.len() - 1));
                all[first.min(last)..=last].to_vec()
            }
        }
    }

    /// The smallest rectangle holding all its cells.
    pub fn bounds(&self) -> CellRect {
        match *self {
            Footprint::Rect(area) => area,
            Footprint::Line { .. } => {
                let cells = self.cells();
                let first = cells.first().copied().expect("a line has cells");
                cells.iter().fold(
                    CellRect {
                        min: first,
                        max: first,
                    },
                    |r, &c| union(r, CellRect { min: c, max: c }),
                )
            }
        }
    }

    pub fn contains(&self, cell: Cell) -> bool {
        match *self {
            Footprint::Rect(area) => contains(area, cell),
            Footprint::Line { .. } => self.cells().contains(&cell),
        }
    }

    /// The cells it shares with `other`.
    pub fn shared(&self, other: &Footprint) -> Vec<Cell> {
        if !overlap(self.bounds(), other.bounds()) {
            return Vec::new();
        }
        let theirs = other.cells();
        self.cells()
            .into_iter()
            .filter(|c| theirs.contains(c))
            .collect()
    }

    /// The ends of the whole line it's a piece of; none for a rectangle.
    pub fn line_ends(&self) -> Option<(Cell, Cell)> {
        match *self {
            Footprint::Rect(_) => None,
            Footprint::Line { from, to, .. } => Some((from, to)),
        }
    }

    /// The ends of what it was laid out as: the whole line it's a piece of, or a rectangle's
    /// corner cells. Engineers on a `Construct` order find their site by them.
    pub fn ends(&self) -> (Cell, Cell) {
        match *self {
            Footprint::Rect(area) => (area.min, area.max),
            Footprint::Line { from, to, .. } => (from, to),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StructureState {
    /// Sandbags, a roadblock, a trench: it's there, with `hp` hit points left.
    Standing { hp: Scalar },
    /// Being built by engineers during the assault: `work` soldier-ticks have gone into it,
    /// its cells done in order from the first; `hp` hit points left.
    Site { work: Duration, hp: Scalar },
    /// A minefield with `charges` mines left.
    Armed { charges: u32 },
}

impl Structure {
    /// Whether it's built and standing (not a site, not a minefield).
    pub fn standing(&self) -> bool {
        matches!(self.state, StructureState::Standing { .. })
    }

    /// Mines left (0 for anything but a minefield).
    pub fn charges(&self) -> u32 {
        match self.state {
            StructureState::Standing { .. } | StructureState::Site { .. } => 0,
            StructureState::Armed { charges } => charges,
        }
    }

    /// How many of its cells stand (in `Footprint::cells` order): all, or as many as the
    /// work on a site has built, at `kind`'s work per cell.
    pub fn built(&self, kind: &StructureKind) -> usize {
        let cells = self.footprint.cells().len();
        match (self.state, kind.work) {
            (StructureState::Site { work, .. }, Some(per_cell)) => {
                usize::try_from(work.0 / per_cell.0.max(1)).map_or(cells, |n| n.min(cells))
            }
            (StructureState::Site { .. }, None) => 0,
            (StructureState::Standing { .. } | StructureState::Armed { .. }, _) => cells,
        }
    }

    /// How far the work on a site's next cell has come, 0–1 (0 for anything but a site).
    #[allow(clippy::cast_precision_loss)] // work per cell is far below 2^24 ticks
    pub fn cell_progress(&self, kind: &StructureKind) -> Scalar {
        match (self.state, kind.work) {
            (StructureState::Site { work, .. }, Some(per_cell)) => {
                let per_cell = per_cell.0.max(1);
                (work.0 % per_cell) as Scalar / per_cell as Scalar
            }
            _ => 0.0,
        }
    }

    /// The cells that stand: all but a site's cells not built yet.
    pub fn built_cells(&self, kind: &StructureKind) -> Vec<Cell> {
        let mut cells = self.footprint.cells();
        cells.truncate(self.built(kind));
        cells
    }

    /// The work it takes to build all of it, at `kind`'s work per cell; none if it can't be.
    pub fn work_needed(&self, kind: &StructureKind) -> Option<Duration> {
        let cells = u32::try_from(self.footprint.cells().len()).expect("structures are small");
        kind.work.map(|w| Duration(w.0.saturating_mul(cells)))
    }
}

/// How the client names a structure, as `SquadRef` names a squad.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct StructureRef {
    pub index: u32,
    pub version: u32,
}

impl StructureRef {
    pub fn of(id: StructureId) -> StructureRef {
        let (index, version) = key_parts(id);
        StructureRef { index, version }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Structures {
    store: SlotMap<StructureId, Structure>,
}

impl Structures {
    pub(super) fn insert(&mut self, s: Structure) -> StructureId {
        self.store.insert(s)
    }

    pub(super) fn remove(&mut self, id: StructureId) -> Option<Structure> {
        self.store.remove(id)
    }

    pub(super) fn get_mut(&mut self, id: StructureId) -> Option<&mut Structure> {
        self.store.get_mut(id)
    }

    pub fn get(&self, id: StructureId) -> Option<&Structure> {
        self.store.get(id)
    }

    /// The live structure a ref names. A stale or invented ref finds nothing.
    pub fn find(&self, r: StructureRef) -> Option<StructureId> {
        key_from_parts(r.index, r.version).filter(|&id| self.store.contains_key(id))
    }

    /// All structures in store order (deterministic).
    pub fn iter(&self) -> impl Iterator<Item = (StructureId, &Structure)> {
        self.store.iter()
    }

    pub fn len(&self) -> usize {
        self.store.len()
    }

    pub fn is_empty(&self) -> bool {
        self.store.is_empty()
    }

    /// The first structure (in store order) with a cell in `area`.
    pub fn overlapping(&self, area: CellRect) -> Option<(StructureId, &Structure)> {
        self.store
            .iter()
            .find(|(_, s)| !s.footprint.shared(&Footprint::Rect(area)).is_empty())
    }
}

/// Whether two cell rectangles share a cell.
pub fn overlap(a: CellRect, b: CellRect) -> bool {
    a.min.x <= b.max.x && b.min.x <= a.max.x && a.min.y <= b.max.y && b.min.y <= a.max.y
}

/// Whether `cell` is inside `area`.
pub fn contains(area: CellRect, cell: Cell) -> bool {
    (area.min.x..=area.max.x).contains(&cell.x) && (area.min.y..=area.max.y).contains(&cell.y)
}

/// Every cell of `area`, row by row.
pub fn cells(area: CellRect) -> impl Iterator<Item = Cell> {
    (area.min.y..=area.max.y)
        .flat_map(move |y| (area.min.x..=area.max.x).map(move |x| Cell { x, y }))
}

/// The smallest rectangle holding both.
pub fn union(a: CellRect, b: CellRect) -> CellRect {
    CellRect {
        min: Cell {
            x: a.min.x.min(b.min.x),
            y: a.min.y.min(b.min.y),
        },
        max: Cell {
            x: a.max.x.max(b.max.x),
            y: a.max.y.max(b.max.y),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x0: u32, y0: u32, x1: u32, y1: u32) -> CellRect {
        CellRect {
            min: Cell { x: x0, y: y0 },
            max: Cell { x: x1, y: y1 },
        }
    }

    #[test]
    fn rectangles_overlap_when_they_share_a_cell() {
        assert!(overlap(rect(0, 0, 3, 0), rect(3, 0, 5, 2)));
        assert!(!overlap(rect(0, 0, 3, 0), rect(4, 0, 5, 2)));
        assert!(!overlap(rect(0, 0, 3, 0), rect(0, 1, 3, 1)));
        assert_eq!(cells(rect(1, 1, 2, 2)).count(), 4);
        assert_eq!(union(rect(0, 0, 1, 1), rect(3, 4, 3, 4)), rect(0, 0, 3, 4));
    }

    #[test]
    fn a_line_piece_holds_its_run_of_the_line() {
        let line = Footprint::Line {
            from: Cell { x: 0, y: 0 },
            to: Cell { x: 4, y: 2 },
            first: 2,
            last: 4,
        };
        let all = line_cells(Cell { x: 0, y: 0 }, Cell { x: 4, y: 2 });
        assert_eq!(line.cells(), all[2..=4]);
        assert!(line.contains(all[3]) && !line.contains(all[1]));
        let b = line.bounds();
        assert!(line.cells().iter().all(|&c| contains(b, c)));
        assert_eq!(
            Footprint::along(rect(3, 5, 6, 5)).cells(),
            cells(rect(3, 5, 6, 5)).collect::<Vec<_>>()
        );
        assert_eq!(
            Footprint::along(rect(3, 5, 3, 8)).bounds(),
            rect(3, 5, 3, 8)
        );
        let crossing = Footprint::line(Cell { x: 2, y: 0 }, Cell { x: 2, y: 4 });
        assert_eq!(
            Footprint::along(rect(0, 2, 4, 2)).shared(&crossing),
            [Cell { x: 2, y: 2 }]
        );
    }

    #[test]
    fn refs_name_live_structures_only() {
        let mut s = Structures::default();
        let a = s.insert(Structure {
            def: StructureDefId(0),
            side: Side::Defender,
            footprint: Footprint::Rect(rect(0, 0, 0, 0)),
            state: StructureState::Standing { hp: 100.0 },
        });
        let r = StructureRef::of(a);
        assert_eq!(
            r,
            StructureRef {
                index: 1,
                version: 1
            }
        );
        assert_eq!(s.find(r), Some(a));
        s.remove(a);
        assert_eq!(s.find(r), None);
        assert_eq!(
            s.find(StructureRef {
                index: 1,
                version: 2
            }),
            None
        );
    }
}
