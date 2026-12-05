//! Sectors: named areas of the map, and which of them border each other.
//!
//! The grid comes from the map file; adjacency is derived from it at load. Adjacency is
//! geometric: whether a border can be *crossed* (a river without a bridge) is a movement
//! question for M3's flow fields.

use std::collections::BTreeMap;

use crate::core::grid::{Cell, Grid};
use crate::core::ids::SectorId;
use crate::core::math::Vec2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sector {
    /// The sector's symbol in the map file's `sectorGrid`.
    pub key: char,
    pub name: String,
    /// How many cells it covers. Derived from the grid at load.
    pub cells: u32,
}

/// Two sectors whose cells touch along an edge. `a < b`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Border {
    pub a: SectorId,
    pub b: SectorId,
    /// How many pairs of cells touch.
    pub length: u32,
}

/// Two cells of different sectors that touch along an edge, and the index of their border in
/// `Sectors::borders`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Touch {
    pub here: Cell,
    pub there: Cell,
    pub border: usize,
}

#[derive(Clone, Debug)]
pub struct Sectors {
    list: Vec<Sector>,
    grid: Grid<SectorId>,
    /// Sorted by `(a, b)`.
    borders: Vec<Border>,
    /// Every touching pair, in grid order: what crossability looks at, so it needn't scan
    /// every cell of a large map when the ground changes.
    touches: Vec<Touch>,
}

impl Sectors {
    /// Sectors from their keys and names (in file order) and the grid of their IDs.
    pub fn new(names: Vec<(char, String)>, grid: Grid<SectorId>) -> Sectors {
        let mut list: Vec<Sector> = names
            .into_iter()
            .map(|(key, name)| Sector {
                key,
                name,
                cells: 0,
            })
            .collect();
        for id in grid.as_slice() {
            list[id.index()].cells += 1;
        }
        let borders = borders(&grid);
        let touches = touches(&grid, &borders);
        Sectors {
            list,
            grid,
            borders,
            touches,
        }
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn get(&self, id: SectorId) -> &Sector {
        &self.list[id.index()]
    }

    /// All sectors, in file order.
    pub fn iter(&self) -> impl Iterator<Item = (SectorId, &Sector)> {
        (0u16..).map(SectorId).zip(&self.list)
    }

    pub fn grid(&self) -> &Grid<SectorId> {
        &self.grid
    }

    pub fn borders(&self) -> &[Border] {
        &self.borders
    }

    /// Every pair of touching cells of different sectors, with its border.
    pub fn touches(&self) -> &[Touch] {
        &self.touches
    }

    /// The sector at `pos` (meters). Positions outside the map count as the nearest edge cell.
    pub fn sector_at(&self, pos: Vec2) -> SectorId {
        *self.grid.get(self.grid.cell_of(pos))
    }

    /// The sectors bordering `id`, in ID order.
    pub fn neighbours(&self, id: SectorId) -> impl Iterator<Item = SectorId> + '_ {
        self.borders.iter().filter_map(move |b| {
            if b.a == id {
                Some(b.b)
            } else if b.b == id {
                Some(b.a)
            } else {
                None
            }
        })
    }
}

/// Counts touching cell pairs between different sectors, looking east and south of each cell.
fn borders(grid: &Grid<SectorId>) -> Vec<Border> {
    let mut lengths: BTreeMap<(SectorId, SectorId), u32> = BTreeMap::new();
    for y in 0..grid.height() {
        for x in 0..grid.width() {
            let here = *grid.get(Cell { x, y });
            let east = (x + 1 < grid.width()).then(|| *grid.get(Cell { x: x + 1, y }));
            let south = (y + 1 < grid.height()).then(|| *grid.get(Cell { x, y: y + 1 }));
            for there in [east, south].into_iter().flatten() {
                if there != here {
                    *lengths
                        .entry((here.min(there), here.max(there)))
                        .or_default() += 1;
                }
            }
        }
    }
    lengths
        .into_iter()
        .map(|((a, b), length)| Border { a, b, length })
        .collect()
}

/// The touching pairs, looking east and south of each cell, in grid order.
fn touches(grid: &Grid<SectorId>, borders: &[Border]) -> Vec<Touch> {
    let mut out = Vec::new();
    for y in 0..grid.height() {
        for x in 0..grid.width() {
            let here = Cell { x, y };
            let a = *grid.get(here);
            let east = (x + 1 < grid.width()).then_some(Cell { x: x + 1, y });
            let south = (y + 1 < grid.height()).then_some(Cell { x, y: y + 1 });
            for there in [east, south].into_iter().flatten() {
                let b = *grid.get(there);
                if a == b {
                    continue;
                }
                let key = (a.min(b), a.max(b));
                if let Ok(border) = borders.binary_search_by_key(&key, |r| (r.a, r.b)) {
                    out.push(Touch {
                        here,
                        there,
                        border,
                    });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::math::vec2;

    /// `AABBBC` / `AABBBC`: three sectors in a strip, 2 m cells.
    fn strip() -> Sectors {
        let row = [0, 0, 1, 1, 1, 2].map(SectorId);
        let cells = [row, row].concat();
        let names = ['A', 'B', 'C']
            .into_iter()
            .map(|k| (k, format!("Sector {k}")))
            .collect();
        Sectors::new(names, Grid::from_cells(6, 2, 2.0, cells))
    }

    #[test]
    fn counts_cells_per_sector() {
        let s = strip();
        let cells: Vec<u32> = s.iter().map(|(_, sector)| sector.cells).collect();
        assert_eq!(cells, [4, 6, 2]);
        assert_eq!(s.get(SectorId(1)).name, "Sector B");
    }

    #[test]
    fn adjacency_of_a_strip() {
        let s = strip();
        assert_eq!(
            s.borders(),
            [
                Border {
                    a: SectorId(0),
                    b: SectorId(1),
                    length: 2
                },
                Border {
                    a: SectorId(1),
                    b: SectorId(2),
                    length: 2
                },
            ]
        );
        assert_eq!(
            s.neighbours(SectorId(1)).collect::<Vec<_>>(),
            [SectorId(0), SectorId(2)]
        );
        assert_eq!(s.neighbours(SectorId(0)).collect::<Vec<_>>(), [SectorId(1)]);
    }

    #[test]
    fn sector_at_cell_edges_and_the_map_border() {
        let s = strip();
        assert_eq!(s.sector_at(vec2(0.0, 0.0)), SectorId(0));
        assert_eq!(s.sector_at(vec2(3.99, 1.0)), SectorId(0));
        assert_eq!(s.sector_at(vec2(4.0, 1.0)), SectorId(1)); // a cell edge belongs to the next cell
        assert_eq!(s.sector_at(vec2(12.0, 4.0)), SectorId(2)); // the far corner
        assert_eq!(s.sector_at(vec2(-3.0, 50.0)), SectorId(0)); // outside: nearest edge cell
    }
}
