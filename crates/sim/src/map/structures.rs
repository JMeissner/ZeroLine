//! Structures: what the player builds in prep (sandbags, roadblocks, minefields). They
//! belong to the map, beside the destructibles. Written only by `map::build` (and by
//! `map::demolish`, which takes a structure down with the bridge it stands on).

use serde::{Deserialize, Serialize};
use slotmap::SlotMap;

use crate::core::grid::{Cell, CellRect};
use crate::core::ids::{StructureDefId, StructureId, key_from_parts, key_parts};
use crate::core::math::Scalar;
use crate::forces::Side;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Structure {
    pub def: StructureDefId,
    pub side: Side,
    pub area: CellRect,
    pub state: StructureState,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StructureState {
    /// Sandbags, a roadblock: it's there, with `hp` hit points left.
    Standing { hp: Scalar },
    /// A minefield with `charges` mines left.
    Armed { charges: u32 },
}

impl Structure {
    /// Mines left (0 for anything but a minefield).
    pub fn charges(&self) -> u32 {
        match self.state {
            StructureState::Standing { .. } => 0,
            StructureState::Armed { charges } => charges,
        }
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
        self.store.iter().find(|(_, s)| overlap(s.area, area))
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
    fn refs_name_live_structures_only() {
        let mut s = Structures::default();
        let a = s.insert(Structure {
            def: StructureDefId(0),
            side: Side::Defender,
            area: rect(0, 0, 0, 0),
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
