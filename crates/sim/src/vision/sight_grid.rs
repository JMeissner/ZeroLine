//! The sight grid: which 4 m cells block sight. Twice the map's cell size, derived from the
//! ground grid: a sight cell blocks if at least 2 of its ground cells block.

use crate::content::CombatRules;
use crate::core::grid::{Cell, CellRect, Grid};
use crate::core::math::Vec2;
use crate::map::Ground;

/// Ground cells per sight cell, along each side.
pub const SCALE: u32 = 2;
/// A sight cell blocks when at least this many of its ground cells do.
const BLOCKING: u32 = 2;

#[derive(Clone, Debug)]
pub struct SightGrid {
    blocks: Grid<bool>,
}

impl SightGrid {
    pub fn new(ground: &Grid<Ground>, combat: &CombatRules) -> SightGrid {
        let mut blocks = Grid::new(
            ground.width().div_ceil(SCALE),
            ground.height().div_ceil(SCALE),
            ground.cell_size() * 2.0,
            false,
        );
        for y in 0..blocks.height() {
            for x in 0..blocks.width() {
                *blocks.get_mut(Cell { x, y }) = derive(ground, combat, x, y);
            }
        }
        SightGrid { blocks }
    }

    /// Re-derives the sight cells over `area` (in ground cells), after the ground changed.
    pub fn patch(&mut self, ground: &Grid<Ground>, combat: &CombatRules, area: CellRect) {
        for y in area.min.y / SCALE..=area.max.y / SCALE {
            for x in area.min.x / SCALE..=area.max.x / SCALE {
                *self.blocks.get_mut(Cell { x, y }) = derive(ground, combat, x, y);
            }
        }
    }

    pub fn width(&self) -> u32 {
        self.blocks.width()
    }

    pub fn height(&self) -> u32 {
        self.blocks.height()
    }

    /// m.
    pub fn cell_size(&self) -> f32 {
        self.blocks.cell_size()
    }

    /// Whether the cell blocks sight. Outside the grid counts as blocking.
    #[allow(clippy::cast_sign_loss)] // a negative coordinate wraps to a huge one: outside
    #[inline]
    pub fn blocks(&self, x: i32, y: i32) -> bool {
        let (x, y, w) = (x as u32, y as u32, self.blocks.width());
        if x >= w || y >= self.blocks.height() {
            return true;
        }
        self.blocks.as_slice()[(y * w + x) as usize]
    }

    /// The sight cell containing `pos` (clamped to the grid).
    pub fn cell_of(&self, pos: Vec2) -> Cell {
        self.blocks.cell_of(pos)
    }
}

fn derive(ground: &Grid<Ground>, combat: &CombatRules, sx: u32, sy: u32) -> bool {
    let mut count = 0;
    for y in sy * SCALE..((sy + 1) * SCALE).min(ground.height()) {
        for x in sx * SCALE..((sx + 1) * SCALE).min(ground.width()) {
            if combat.blocks_sight(ground.get(Cell { x, y }).kind()) {
                count += 1;
            }
        }
    }
    count >= BLOCKING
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
    fn two_blocking_ground_cells_block_a_sight_cell() {
        let map = Map::load(&TestMap::rows(&["T.TT..", "..T..."]).build()).unwrap();
        let g = grid(&map);
        assert_eq!((g.width(), g.height()), (3, 1));
        assert!(!g.blocks(0, 0));
        assert!(g.blocks(1, 0));
        assert!(!g.blocks(2, 0));
        assert!(g.blocks(-1, 0) && g.blocks(3, 0) && g.blocks(0, 1));
    }

    #[test]
    fn rubble_clears_what_a_building_blocked() {
        let def = TestMap::open(6, 6)
            .building("House", rect(2, 2, 2, 2), 2)
            .build();
        let mut map = Map::load(&def).unwrap();
        let content = shipped_content();
        let mut g = SightGrid::new(map.ground(), content.combat());
        assert!(g.blocks(1, 1));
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
        assert!(!g.blocks(1, 1));
    }
}
