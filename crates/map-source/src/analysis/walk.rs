//! Walking the grid: the cost from a cell to every other one over the cells a mover can
//! enter, stepping to the eight neighbours and never cutting a corner past a cell it can't
//! (as movement does), and the way back from any cell.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use sim::content::{Cost, MovementClassDef};
use sim::core::grid::{Cell, Grid};
use sim::map::Map;

/// Thousandths of a cell per straight step and per diagonal one.
pub const STRAIGHT: u64 = 1000;
pub const DIAGONAL: u64 = 1414;

const STEPS: [(i32, i32); 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];

/// The cells a soldier on foot can enter: everything but water and buildings.
pub fn on_foot(map: &Map) -> Grid<bool> {
    let ground = map.ground();
    Grid::from_cells(
        ground.width(),
        ground.height(),
        ground.cell_size(),
        ground.as_slice().iter().map(|g| g.walkable()).collect(),
    )
}

/// The cells a movement class can enter, by its costs.
pub fn passable(map: &Map, class: &MovementClassDef) -> Grid<bool> {
    let ground = map.ground();
    Grid::from_cells(
        ground.width(),
        ground.height(),
        ground.cell_size(),
        ground
            .as_slice()
            .iter()
            .map(|g| !matches!(class.cost.get(g.kind()), Cost::Impassable(_)))
            .collect(),
    )
}

/// The cost to walk from `start` to every cell (`u64::MAX`: can't).
pub fn walk(walkable: &Grid<bool>, start: Cell) -> Vec<u64> {
    let mut cost = vec![u64::MAX; walkable.len()];
    let mut queue = BinaryHeap::new();
    cost[walkable.index(start)] = 0;
    queue.push(Reverse((0, walkable.index(start))));
    while let Some(Reverse((c, i))) = queue.pop() {
        if c > cost[i] {
            continue;
        }
        let here = walkable.cell_at(i);
        for (dx, dy) in STEPS {
            let Some((next, step)) = step(walkable, here, dx, dy) else {
                continue;
            };
            let j = walkable.index(next);
            if c + step < cost[j] {
                cost[j] = c + step;
                queue.push(Reverse((c + step, j)));
            }
        }
    }
    cost
}

/// The neighbour `(dx, dy)` of `here` and the cost of the step there, if it can be taken.
fn step(walkable: &Grid<bool>, here: Cell, dx: i32, dy: i32) -> Option<(Cell, u64)> {
    let next = walkable.offset(here, dx, dy)?;
    let open = |dx, dy| {
        walkable
            .offset(here, dx, dy)
            .is_some_and(|n| *walkable.get(n))
    };
    if !*walkable.get(next) || (dx != 0 && dy != 0 && !(open(dx, 0) && open(0, dy))) {
        return None;
    }
    Some((
        next,
        if dx != 0 && dy != 0 {
            DIAGONAL
        } else {
            STRAIGHT
        },
    ))
}

/// The way from the walk's start to `to`, start first; empty when `to` can't be reached.
pub fn trace(walkable: &Grid<bool>, cost: &[u64], to: Cell) -> Vec<Cell> {
    if cost[walkable.index(to)] == u64::MAX {
        return Vec::new();
    }
    let mut way = vec![to];
    let mut here = to;
    while cost[walkable.index(here)] > 0 {
        // The neighbour this cell was reached from: one step cheaper by exactly that step.
        let c = cost[walkable.index(here)];
        let from = STEPS.iter().find_map(|&(dx, dy)| {
            let (prev, s) = step(walkable, here, dx, dy)?;
            let p = cost[walkable.index(prev)];
            (p != u64::MAX && p + s == c).then_some(prev)
        });
        let Some(prev) = from else {
            break;
        };
        way.push(prev);
        here = prev;
    }
    way.reverse();
    way
}

/// A cost in meters.
#[allow(clippy::cast_precision_loss)] // costs are far below 2^52
pub fn meters(cost: u64, cell: f64) -> Option<f64> {
    (cost != u64::MAX).then(|| cost as f64 / STRAIGHT as f64 * cell)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_walk_goes_round_a_wall_without_cutting_its_corner() {
        // 3 × 3, the middle column blocked except at the bottom.
        let cells = vec![true, false, true, true, false, true, true, true, true];
        let grid = Grid::from_cells(3, 3, 2.0, cells);
        let cost = walk(&grid, Cell { x: 0, y: 0 });
        // Down, along the bottom and up: every diagonal would cut the wall's corner.
        assert_eq!(cost[grid.index(Cell { x: 2, y: 0 })], 6 * STRAIGHT);
        assert_eq!(cost[grid.index(Cell { x: 1, y: 0 })], u64::MAX);
        let way = trace(&grid, &cost, Cell { x: 2, y: 0 });
        assert_eq!(way.len(), 7);
        assert_eq!(way.first(), Some(&Cell { x: 0, y: 0 }));
        assert_eq!(way.last(), Some(&Cell { x: 2, y: 0 }));
    }
}
