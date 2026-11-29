//! Escape directions: for every cell a movement class can't enter, one step toward the
//! nearest cell it can. That's what gets agents off a bridge blown under them (in M3 they
//! wade to the nearest bank; in M4 the blast hurts them too).
//!
//! It depends only on the ground and the class, not on any goal, so there is one per class,
//! and it works for holding squads too.

use crate::content::MovementClass;
use crate::core::grid::{Cell, Grid};
use crate::map::Ground;
use crate::movement::flow_field::{DIRECTIONS, NO_ROUTE};

/// On passable ground: nowhere to escape to.
pub const HERE: u8 = 8;

/// The distance of the padding around the map: never reached, never one step closer.
const BORDER: u16 = u16::MAX - 1;

/// The order directions are tried in: orthogonal first.
const PREFERENCE: [usize; 8] = [0, 2, 4, 6, 1, 3, 5, 7];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Escape {
    width: u32,
    /// `0..8` toward passable ground, `HERE` on it, `NO_ROUTE` if the class can't stand
    /// anywhere on the map.
    direction: Vec<u8>,
    /// Steps to passable ground (0 on it, `u16::MAX` if there is none).
    distance: Vec<u16>,
}

impl Escape {
    /// A breadth-first search from every passable cell into the others, then each cell
    /// points at a neighbour one step closer: orthogonal ones first, so agents wade
    /// straight to the bank rather than diagonally when both are as near. Runs on the grid
    /// padded with a border that's never reached, so a neighbour is an index offset.
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)] // small values
    pub fn build(ground: &Grid<Ground>, class: &MovementClass) -> Escape {
        let (w, h) = (ground.width() as usize, ground.height() as usize);
        let stride = w + 2;
        let offsets = DIRECTIONS.map(|(dx, dy)| dx as isize + dy as isize * stride as isize);
        let padded = |x: usize, y: usize| (y + 1) * stride + x + 1;
        let mut distance = vec![BORDER; stride * (h + 2)];
        let mut queue: Vec<u32> = Vec::with_capacity(w * h);
        for (y, row) in ground.as_slice().chunks(w).enumerate() {
            for (x, g) in row.iter().enumerate() {
                let i = padded(x, y);
                if class.passable(g.kind()) {
                    distance[i] = 0;
                    queue.push(i as u32);
                } else {
                    distance[i] = u16::MAX;
                }
            }
        }
        // Passable cells come first in the queue; the rest are reached in order of distance.
        let mut next = 0;
        while next < queue.len() {
            let i = queue[next] as usize;
            next += 1;
            let here = distance[i];
            for offset in offsets {
                let j = i.wrapping_add_signed(offset);
                if distance[j] == u16::MAX {
                    distance[j] = here + 1;
                    queue.push(j as u32);
                }
            }
        }
        let mut direction = Vec::with_capacity(w * h);
        let mut unpadded = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let i = padded(x, y);
                let d = distance[i];
                direction.push(match d {
                    0 => HERE,
                    u16::MAX => NO_ROUTE,
                    _ => PREFERENCE
                        .into_iter()
                        .find(|&k| distance[i.wrapping_add_signed(offsets[k])] == d - 1)
                        .map_or(NO_ROUTE, |k| k as u8),
                });
                unpadded.push(d);
            }
        }
        Escape {
            width: ground.width(),
            direction,
            distance: unpadded,
        }
    }

    fn index(&self, cell: Cell) -> usize {
        cell.y as usize * self.width as usize + cell.x as usize
    }

    pub fn direction(&self, cell: Cell) -> u8 {
        self.direction[self.index(cell)]
    }

    pub fn distance(&self, cell: Cell) -> u16 {
        self.distance[self.index(cell)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Map;
    use crate::testing::{TestMap, shipped_content};

    #[test]
    fn every_water_cell_next_to_land_points_at_land() {
        let map = Map::load(&TestMap::rows(&["..~~~..", "..~~~..", "..~~~.."]).build()).unwrap();
        let content = shipped_content();
        let foot = content.class(crate::core::ids::MovementClassId(0));
        let escape = Escape::build(map.ground(), foot);
        let ground = map.ground();
        for i in 0..ground.len() {
            let cell = ground.cell_at(i);
            let kind = ground.get(cell).kind();
            if foot.passable(kind) {
                assert_eq!(escape.direction(cell), HERE);
                continue;
            }
            let (dx, dy) = DIRECTIONS[usize::from(escape.direction(cell))];
            let to = ground.offset(cell, dx, dy).unwrap();
            assert_eq!(escape.distance(to) + 1, escape.distance(cell), "{cell:?}");
            if escape.distance(cell) == 1 {
                assert!(foot.passable(ground.get(to).kind()), "{cell:?}");
            }
        }
        // The middle of the river is two steps from either bank.
        assert_eq!(escape.distance(Cell { x: 3, y: 1 }), 2);
    }
}
