//! Garrison seats: where soldiers sit inside each building. Map data, built at load and
//! never changed. Who sits where is a soldier's stance (`behavior`); how full a building
//! is gets derived from the stances, never stored.
//!
//! A building of capacity `c` gets its perimeter cells first, spread evenly round the walls
//! (seat `i` is perimeter cell `⌊i × P / c⌋`, the perimeter walked clockwise from the
//! top-left corner), then interior cells, row by row, if `c` is larger than the perimeter.
//! So a garrison of any size watches every side.

use crate::core::grid::{Cell, CellRect};
use crate::core::ids::DestructibleId;
use crate::map::{Destructible, DestructibleKind};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seats {
    /// Per destructible, in map order (empty for a bridge).
    seats: Vec<Vec<Cell>>,
}

impl Seats {
    pub fn new(destructibles: &[Destructible]) -> Seats {
        Seats {
            seats: destructibles
                .iter()
                .map(|d| match d.kind {
                    DestructibleKind::Building { capacity } => seats(d.area, capacity),
                    DestructibleKind::Bridge => Vec::new(),
                })
                .collect(),
        }
    }

    /// A building's seats, in seat order.
    pub fn of(&self, building: DestructibleId) -> &[Cell] {
        self.seats.get(building.index()).map_or(&[], Vec::as_slice)
    }
}

#[allow(clippy::cast_possible_truncation)] // capacities and perimeters are small
fn seats(area: CellRect, capacity: u32) -> Vec<Cell> {
    let walls = perimeter(area);
    let p = walls.len();
    let capacity = capacity as usize;
    if capacity <= p {
        return (0..capacity).map(|i| walls[i * p / capacity]).collect();
    }
    let inside = (area.min.y + 1..area.max.y)
        .flat_map(|y| (area.min.x + 1..area.max.x).map(move |x| Cell { x, y }));
    walls.into_iter().chain(inside).take(capacity).collect()
}

/// The cells on the edge of `area`, clockwise from its top-left corner.
fn perimeter(area: CellRect) -> Vec<Cell> {
    let CellRect { min, max } = area;
    let mut cells: Vec<Cell> = (min.x..=max.x).map(|x| Cell { x, y: min.y }).collect();
    cells.extend((min.y + 1..=max.y).map(|y| Cell { x: max.x, y }));
    if max.y > min.y {
        cells.extend((min.x..max.x).rev().map(|x| Cell { x, y: max.y }));
    }
    if max.x > min.x {
        cells.extend((min.y + 1..max.y).rev().map(|y| Cell { x: min.x, y }));
    }
    cells
}

/// Whether `cell` touches `area` from outside (one of the eight neighbours of an edge cell).
pub fn next_to(area: CellRect, cell: Cell) -> bool {
    let inside = |c: Cell| {
        (area.min.x..=area.max.x).contains(&c.x) && (area.min.y..=area.max.y).contains(&c.y)
    };
    let around = cell.x + 1 >= area.min.x
        && cell.x <= area.max.x + 1
        && cell.y + 1 >= area.min.y
        && cell.y <= area.max.y + 1;
    around && !inside(cell)
}

/// The cells just outside `area`, within `width × height` (row by row).
pub fn ring(area: CellRect, width: u32, height: u32) -> Vec<Cell> {
    let (x0, y0) = (area.min.x.saturating_sub(1), area.min.y.saturating_sub(1));
    let (x1, y1) = (
        (area.max.x + 1).min(width - 1),
        (area.max.y + 1).min(height - 1),
    );
    (y0..=y1)
        .flat_map(|y| (x0..=x1).map(move |x| Cell { x, y }))
        .filter(|&c| next_to(area, c))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect6() -> CellRect {
        CellRect {
            min: Cell { x: 10, y: 20 },
            max: Cell { x: 15, y: 25 },
        }
    }

    #[test]
    fn seats_spread_round_all_four_walls() {
        let s = seats(rect6(), 12);
        assert_eq!(s.len(), 12);
        let on = |f: &dyn Fn(&Cell) -> bool| s.iter().filter(|c| f(c)).count();
        assert!(on(&|c| c.y == 20) >= 2, "{s:?}");
        assert!(on(&|c| c.y == 25) >= 2, "{s:?}");
        assert!(on(&|c| c.x == 10) >= 2, "{s:?}");
        assert!(on(&|c| c.x == 15) >= 2, "{s:?}");
        let mut unique = s.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), 12);
        // Seat order is fixed: the first seat is the top-left corner.
        assert_eq!(s[0], Cell { x: 10, y: 20 });
        assert_eq!(s, seats(rect6(), 12));
    }

    #[test]
    fn a_large_capacity_spills_into_the_interior() {
        let s = seats(rect6(), 30);
        assert_eq!(s.len(), 30);
        assert_eq!(perimeter(rect6()).len(), 20);
        assert!(
            s[20..]
                .iter()
                .all(|c| (11..=14).contains(&c.x) && (21..=24).contains(&c.y))
        );
        // More than the building holds: every cell, once.
        assert_eq!(seats(rect6(), 99).len(), 36);
    }

    #[test]
    fn thin_buildings_have_no_repeated_cells() {
        let line = CellRect {
            min: Cell { x: 0, y: 0 },
            max: Cell { x: 3, y: 0 },
        };
        assert_eq!(perimeter(line).len(), 4);
        let one = CellRect {
            min: Cell { x: 2, y: 2 },
            max: Cell { x: 2, y: 2 },
        };
        assert_eq!(perimeter(one), [Cell { x: 2, y: 2 }]);
    }

    #[test]
    fn the_ring_is_every_cell_touching_the_building() {
        let area = CellRect {
            min: Cell { x: 1, y: 1 },
            max: Cell { x: 2, y: 2 },
        };
        assert_eq!(ring(area, 10, 10).len(), 12);
        assert!(next_to(area, Cell { x: 0, y: 0 }));
        assert!(!next_to(area, Cell { x: 1, y: 1 }));
        assert!(!next_to(area, Cell { x: 4, y: 1 }));
        // At the map's edge.
        let corner = CellRect {
            min: Cell { x: 0, y: 0 },
            max: Cell { x: 1, y: 1 },
        };
        assert_eq!(ring(corner, 10, 10).len(), 5);
    }
}
