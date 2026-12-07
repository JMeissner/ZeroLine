//! The sight grid: how far one sees through each 4 m cell. Twice the map's cell size,
//! derived from the ground grid: a sight cell is `Blocked` if at least 2 of its ground cells
//! are, else `Short` if at least 2 are `Short` or `Blocked` (a house in a wood), else `Clear`.
//!
//! It also marks the cells with a `Short` cell within the short sight (`trees_near`): a
//! soldier there looks for himself (`vision::cast_squads`).

use crate::content::{CombatRules, Sight};
use crate::core::grid::{Cell, CellRect, Grid};
use crate::core::math::Vec2;
use crate::map::Ground;

/// Ground cells per sight cell, along each side.
pub const SCALE: u32 = 2;
/// A sight cell takes a kind of sight when at least this many of its ground cells have it
/// (or a stronger one).
const MAJORITY: u32 = 2;

#[derive(Clone, Debug)]
pub struct SightGrid {
    cells: Grid<Sight>,
    /// Whether a `Short` cell lies within `short_reach` cells along both axes.
    trees_near: Grid<bool>,
    /// The short sight in cells, rounded up.
    short_reach: u32,
}

impl SightGrid {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // short sight ≤ 100 m
    pub fn new(ground: &Grid<Ground>, combat: &CombatRules) -> SightGrid {
        let (w, h) = (
            ground.width().div_ceil(SCALE),
            ground.height().div_ceil(SCALE),
        );
        let size = ground.cell_size() * 2.0;
        let mut cells = Grid::new(w, h, size, Sight::Clear);
        for y in 0..h {
            for x in 0..w {
                *cells.get_mut(Cell { x, y }) = derive(ground, combat, x, y);
            }
        }
        let mut grid = SightGrid {
            cells,
            trees_near: Grid::new(w, h, size, false),
            short_reach: (combat.sight.short / size).ceil() as u32,
        };
        grid.mark_trees_near(0, 0, w - 1, h - 1);
        grid
    }

    /// Re-derives the sight cells over `area` (in ground cells), after the ground changed.
    pub fn patch(&mut self, ground: &Grid<Ground>, combat: &CombatRules, area: CellRect) {
        let (x0, y0) = (area.min.x / SCALE, area.min.y / SCALE);
        let (x1, y1) = (area.max.x / SCALE, area.max.y / SCALE);
        for y in y0..=y1 {
            for x in x0..=x1 {
                *self.cells.get_mut(Cell { x, y }) = derive(ground, combat, x, y);
            }
        }
        let r = self.short_reach;
        let (w, h) = (self.width(), self.height());
        self.mark_trees_near(
            x0.saturating_sub(r),
            y0.saturating_sub(r),
            (x1 + r).min(w - 1),
            (y1 + r).min(h - 1),
        );
    }

    pub fn width(&self) -> u32 {
        self.cells.width()
    }

    pub fn height(&self) -> u32 {
        self.cells.height()
    }

    /// m.
    pub fn cell_size(&self) -> f32 {
        self.cells.cell_size()
    }

    /// How far one sees through the cell. Outside the grid is `Blocked`.
    #[allow(clippy::cast_sign_loss)] // a negative coordinate wraps to a huge one: outside
    #[inline]
    pub fn sight(&self, x: i32, y: i32) -> Sight {
        let (x, y, w) = (x as u32, y as u32, self.cells.width());
        if x >= w || y >= self.cells.height() {
            return Sight::Blocked;
        }
        self.cells.as_slice()[(y * w + x) as usize]
    }

    /// The short sight in whole cells, rounded up.
    #[allow(clippy::cast_possible_wrap)] // a few cells
    pub fn short_reach(&self) -> i32 {
        self.short_reach as i32
    }

    /// Whether a `Short` cell (trees) lies within the short sight of `cell`, along both axes.
    pub fn trees_near(&self, cell: Cell) -> bool {
        *self.trees_near.get(cell)
    }

    /// The sight cell containing `pos` (clamped to the grid).
    pub fn cell_of(&self, pos: Vec2) -> Cell {
        self.cells.cell_of(pos)
    }

    /// Sets `trees_near` over the cells `x0..=x1` × `y0..=y1`: a window of `short_reach`
    /// cells each way, counted along the rows and then down the columns.
    fn mark_trees_near(&mut self, x0: u32, y0: u32, x1: u32, y1: u32) {
        let reach = self.short_reach;
        let (width, height) = (self.width(), self.height());
        let short = |x: u32, y: u32| *self.cells.get(Cell { x, y }) == Sight::Short;
        // Rows y0 - reach ..= y1 + reach: is there a tree within reach along the row?
        let (top, bottom) = (y0.saturating_sub(reach), (y1 + reach).min(height - 1));
        let (left, right) = (x0.saturating_sub(reach), (x1 + reach).min(width - 1));
        let span = (x1 - x0 + 1) as usize;
        let mut along = vec![false; span * (bottom - top + 1) as usize];
        // Trees in the row left of each column, from `left`.
        let mut before = vec![0u32; (right - left + 2) as usize];
        for y in top..=bottom {
            for x in left..=right {
                let i = (x - left) as usize;
                before[i + 1] = before[i] + u32::from(short(x, y));
            }
            for x in x0..=x1 {
                let from = x.saturating_sub(reach).max(left) - left;
                let to = (x + reach).min(right) - left + 1;
                along[(y - top) as usize * span + (x - x0) as usize] =
                    before[to as usize] > before[from as usize];
            }
        }
        for x in x0..=x1 {
            let column = (x - x0) as usize;
            for y in y0..=y1 {
                let rows = y.saturating_sub(reach).max(top)..=(y + reach).min(bottom);
                let near = rows
                    .into_iter()
                    .any(|row| along[(row - top) as usize * span + column]);
                *self.trees_near.get_mut(Cell { x, y }) = near;
            }
        }
    }
}

fn derive(ground: &Grid<Ground>, combat: &CombatRules, sx: u32, sy: u32) -> Sight {
    let (mut blocked, mut short) = (0, 0);
    for y in sy * SCALE..((sy + 1) * SCALE).min(ground.height()) {
        for x in sx * SCALE..((sx + 1) * SCALE).min(ground.width()) {
            match combat.sight.of(ground.get(Cell { x, y }).kind()) {
                Sight::Clear => {}
                Sight::Short => short += 1,
                Sight::Blocked => blocked += 1,
            }
        }
    }
    if blocked >= MAJORITY {
        Sight::Blocked
    } else if blocked + short >= MAJORITY {
        Sight::Short
    } else {
        Sight::Clear
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::events::{Demolish, EventQueue};
    use crate::core::ids::DestructibleId;
    use crate::map::Map;
    use crate::testing::{TestMap, rect, shipped_content};

    fn grid(map: &Map) -> SightGrid {
        SightGrid::new(map.ground(), shipped_content().combat())
    }

    #[test]
    fn two_forest_ground_cells_make_a_short_sight_cell() {
        let map = Map::load(&TestMap::rows(&["T.TT..", "..T..."]).build()).unwrap();
        let g = grid(&map);
        assert_eq!((g.width(), g.height()), (3, 1));
        assert_eq!(g.sight(0, 0), Sight::Clear);
        assert_eq!(g.sight(1, 0), Sight::Short);
        assert_eq!(g.sight(2, 0), Sight::Clear);
        for (x, y) in [(-1, 0), (3, 0), (0, 1)] {
            assert_eq!(g.sight(x, y), Sight::Blocked, "outside");
        }
    }

    #[test]
    fn a_house_cell_in_a_wood_is_short_and_two_are_blocked() {
        let def = TestMap::rows(&["TTTT", "TTTT", "TTTT", "TTTT"])
            .building("House", rect(1, 1, 2, 2), 2)
            .build();
        let g = grid(&Map::load(&def).unwrap());
        // Each sight cell holds one of the house's four ground cells.
        assert!((0..2).all(|y| (0..2).all(|x| g.sight(x, y) == Sight::Short)));
        let def = TestMap::open(4, 4)
            .building("House", rect(2, 2, 2, 2), 2)
            .build();
        assert_eq!(grid(&Map::load(&def).unwrap()).sight(1, 1), Sight::Blocked);
    }

    #[test]
    fn trees_near_reaches_the_short_sight_each_way() {
        // One tree cell, sight cell (20, 10); the shipped short sight is 25 m: 7 cells.
        let mut rows = vec![".".repeat(80); 40];
        rows[20].replace_range(40..42, "TT");
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        let g = grid(&Map::load(&TestMap::rows(&rows).build()).unwrap());
        let near = |x, y| g.trees_near(Cell { x, y });
        for (x, y) in [(20, 10), (13, 10), (27, 10), (20, 3), (20, 17), (13, 17)] {
            assert!(near(x, y), "{x}, {y}");
        }
        for (x, y) in [(12, 10), (28, 10), (20, 2), (20, 18), (0, 0)] {
            assert!(!near(x, y), "{x}, {y}");
        }
    }

    #[test]
    fn a_patch_marks_trees_near_as_a_full_build_does() {
        // Two 4 m clumps of trees, sight cells (5, 5) and (30, 20). A patch re-marks the area
        // and the short sight round it, as a full build does, and nothing else.
        let mut rows = vec![".".repeat(70); 50];
        for (x, y) in [(10, 10), (60, 40)] {
            rows[y].replace_range(x..x + 2, "TT");
            rows[y + 1].replace_range(x..x + 2, "TT");
        }
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        let map = Map::load(&TestMap::rows(&rows).build()).unwrap();
        let full = grid(&map);
        let marked = full.trees_near.as_slice().iter().filter(|&&n| n).count();
        assert!(0 < marked && marked < full.trees_near.as_slice().len());
        let r = full.short_reach;
        for (x0, y0, x1, y1) in [(0, 0, 3, 3), (60, 40, 69, 49), (20, 10, 30, 12)] {
            let mut patched = grid(&map);
            patched.trees_near = Grid::new(full.width(), full.height(), full.cell_size(), true);
            let area = CellRect {
                min: Cell { x: x0, y: y0 },
                max: Cell { x: x1, y: y1 },
            };
            patched.patch(map.ground(), shipped_content().combat(), area);
            for y in 0..full.height() {
                for x in 0..full.width() {
                    let c = Cell { x, y };
                    let inside = (x0 / SCALE).saturating_sub(r) <= x
                        && x <= x1 / SCALE + r
                        && (y0 / SCALE).saturating_sub(r) <= y
                        && y <= y1 / SCALE + r;
                    let want = if inside { full.trees_near(c) } else { true };
                    assert_eq!(patched.trees_near(c), want, "{x}, {y} after {area:?}");
                }
            }
        }
    }

    #[test]
    fn rubble_clears_what_a_building_blocked() {
        let def = TestMap::open(6, 6)
            .building("House", rect(2, 2, 2, 2), 2)
            .build();
        let mut map = Map::load(&def).unwrap();
        let content = shipped_content();
        let mut g = SightGrid::new(map.ground(), content.combat());
        assert_eq!(g.sight(1, 1), Sight::Blocked);
        let area = map.destructibles()[0].area;
        let mut requests = EventQueue::default();
        requests.push(Demolish {
            target: DestructibleId(0),
        });
        crate::map::demolish(
            &mut map,
            &content,
            &requests,
            &mut EventQueue::default(),
            &mut EventQueue::default(),
            &mut EventQueue::default(),
            &mut EventQueue::default(),
        );
        g.patch(map.ground(), content.combat(), area);
        assert_eq!(g.sight(1, 1), Sight::Clear);
    }
}
