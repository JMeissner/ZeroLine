//! Escape directions: for every cell a movement class can't enter, one step toward the
//! nearest cell it can. That's what gets agents off a bridge blown under them (in M3 they
//! wade to the nearest bank; in M4 the blast hurts them too).
//!
//! It depends only on the ground and the class, not on any goal, so there is one per class,
//! and it works for holding squads too.

use crate::content::MovementClass;
use crate::core::grid::{Cell, CellRect, Grid};
use crate::map::Ground;
use crate::movement::flow_field::{DIRECTIONS, NO_ROUTE};

/// On passable ground: nowhere to escape to.
pub const HERE: u8 = 8;

/// The distance of the padding around the map: never reached, never one step closer.
const BORDER: u16 = u16::MAX - 1;

/// The order directions are tried in: orthogonal first.
const PREFERENCE: [usize; 8] = [0, 2, 4, 6, 1, 3, 5, 7];

/// How far around a change `repair` recomputes, in cells. A cell further away keeps its
/// distance as long as it's nearer than this to passable ground (else: a full build).
const MARGIN: u32 = 16;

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

    /// The field after the ground changed inside `area`, as `build` would make it, but
    /// recomputed only within `MARGIN` cells of the change: a search from the passable
    /// cells there and from the ring around that window, whose distances can't have
    /// changed while each is under `MARGIN` (a nearer passable cell would be on its way).
    /// If one isn't, the whole field is built again.
    pub fn repair(&mut self, ground: &Grid<Ground>, class: &MovementClass, area: CellRect) {
        let (columns, rows) = (ground.width(), ground.height());
        let window = CellRect {
            min: Cell {
                x: area.min.x.saturating_sub(MARGIN),
                y: area.min.y.saturating_sub(MARGIN),
            },
            max: Cell {
                x: (area.max.x + MARGIN).min(columns - 1),
                y: (area.max.y + MARGIN).min(rows - 1),
            },
        };
        let inside = |c: Cell| {
            c.x >= window.min.x && c.x <= window.max.x && c.y >= window.min.y && c.y <= window.max.y
        };
        // Level by level: the cells at each distance, seeds first.
        let mut levels: Vec<Vec<Cell>> = vec![Vec::new(); MARGIN as usize];
        for c in ring(window, columns, rows) {
            let d = self.distance(c);
            if u32::from(d) >= MARGIN {
                *self = Escape::build(ground, class);
                return;
            }
            levels[usize::from(d)].push(c);
        }
        for y in window.min.y..=window.max.y {
            for x in window.min.x..=window.max.x {
                let c = Cell { x, y };
                let i = self.index(c);
                if class.passable(ground.get(c).kind()) {
                    self.distance[i] = 0;
                    levels[0].push(c);
                } else {
                    self.distance[i] = u16::MAX;
                }
            }
        }
        let mut level_at = 0;
        while level_at < levels.len() {
            let level = std::mem::take(&mut levels[level_at]);
            for &c in &level {
                for (dx, dy) in DIRECTIONS {
                    let Some(near) = ground.offset(c, dx, dy) else {
                        continue;
                    };
                    let j = self.index(near);
                    if inside(near) && self.distance[j] == u16::MAX {
                        #[allow(clippy::cast_possible_truncation)] // under u16::MAX levels
                        let next = level_at as u16 + 1;
                        self.distance[j] = next;
                        if levels.len() <= level_at + 1 {
                            levels.push(Vec::new());
                        }
                        levels[level_at + 1].push(near);
                    }
                }
            }
            level_at += 1;
        }
        // Directions read the neighbours' distances: the window and the ring around it.
        let (x0, y0) = (
            window.min.x.saturating_sub(1),
            window.min.y.saturating_sub(1),
        );
        let (x1, y1) = (
            (window.max.x + 1).min(columns - 1),
            (window.max.y + 1).min(rows - 1),
        );
        for y in y0..=y1 {
            for x in x0..=x1 {
                let c = Cell { x, y };
                let i = self.index(c);
                self.direction[i] = self.pointing(ground, c);
            }
        }
    }

    /// A cell's direction from the distances: as `build` picks it.
    #[allow(clippy::cast_possible_truncation)] // k < 8
    fn pointing(&self, ground: &Grid<Ground>, c: Cell) -> u8 {
        match self.distance(c) {
            0 => HERE,
            u16::MAX => NO_ROUTE,
            d => PREFERENCE
                .into_iter()
                .find(|&k| {
                    let (dx, dy) = DIRECTIONS[k];
                    ground
                        .offset(c, dx, dy)
                        .is_some_and(|n| self.distance(n) == d - 1)
                })
                .map_or(NO_ROUTE, |k| k as u8),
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

/// The cells just outside `window` that are on the map.
fn ring(window: CellRect, w: u32, h: u32) -> impl Iterator<Item = Cell> {
    let (x0, y0) = (i64::from(window.min.x) - 1, i64::from(window.min.y) - 1);
    let (x1, y1) = (i64::from(window.max.x) + 1, i64::from(window.max.y) + 1);
    (y0..=y1)
        .flat_map(move |y| (x0..=x1).map(move |x| (x, y)))
        .filter(move |&(x, y)| x == x0 || x == x1 || y == y0 || y == y1)
        .filter(move |&(x, y)| x >= 0 && y >= 0 && x < i64::from(w) && y < i64::from(h))
        .map(|(x, y)| Cell {
            x: u32::try_from(x).unwrap_or(0),
            y: u32::try_from(y).unwrap_or(0),
        })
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

    /// The smallest rectangle holding every cell where two grids differ.
    fn changed(a: &Grid<Ground>, b: &Grid<Ground>) -> CellRect {
        let cells: Vec<Cell> = (0..a.len())
            .map(|i| a.cell_at(i))
            .filter(|&c| a.get(c).kind() != b.get(c).kind())
            .collect();
        CellRect {
            min: Cell {
                x: cells.iter().map(|c| c.x).min().unwrap(),
                y: cells.iter().map(|c| c.y).min().unwrap(),
            },
            max: Cell {
                x: cells.iter().map(|c| c.x).max().unwrap(),
                y: cells.iter().map(|c| c.y).max().unwrap(),
            },
        }
    }

    #[test]
    fn a_repair_is_the_field_built_again() {
        let content = shipped_content();
        let foot = content.class(crate::core::ids::MovementClassId(0));
        let wide = |rows: &[String]| {
            let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
            Map::load(&TestMap::rows(&rows).build()).unwrap()
        };
        // A bridge of land across a wide river goes; then a lake fills a field far from
        // any bank (deeper than the margin: the repair builds it all again).
        let row = |s: &str| s.repeat(3);
        let before_rows: Vec<String> = (0..40)
            .map(|y| {
                if y == 20 {
                    row("..~~~~~..........")
                } else {
                    row("..~~~~~~~~~......")
                }
            })
            .collect();
        let after_rows: Vec<String> = (0..40).map(|_| row("..~~~~~~~~~......")).collect();
        let lake_rows: Vec<String> = (0..40).map(|_| format!("..{}", "~".repeat(49))).collect();
        let maps = [wide(&before_rows), wide(&after_rows), wide(&lake_rows)];
        for pair in maps.windows(2) {
            let (a, b) = (pair[0].ground(), pair[1].ground());
            let mut repaired = Escape::build(a, foot);
            repaired.repair(b, foot, changed(a, b));
            assert_eq!(repaired, Escape::build(b, foot));
        }
    }
}
