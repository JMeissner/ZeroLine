//! One flow field: for every cell, the cheapest way to a goal (one cell, or the nearest of
//! several) for one movement class.
//!
//! Built with Dial's algorithm (a bucket queue over integer costs): near-linear time, and
//! its visiting order is fixed by bucket and insertion order, so it is deterministic without
//! comparing floats. Moves are 8-connected, with no corner cutting past a cell the class
//! can't enter.

use crate::core::grid::{Cell, Grid};
use crate::map::{Ground, GroundKind};
use crate::movement::costs::StepCosts;

/// The eight directions as `(dx, dy)`: east first, then clockwise on screen (y points down).
/// Even indices are orthogonal, odd ones diagonal.
pub const DIRECTIONS: [(i32, i32); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];

/// A cell's direction: `0..8` (an index into `DIRECTIONS`), or one of these.
pub const GOAL: u8 = 8;
/// Passable, but the goal can't be reached from here.
pub const NO_ROUTE: u8 = 9;
/// The class can't be here at all (see `Escape` for how to get out).
pub const BLOCKED: u8 = 10;

const UNREACHED: u32 = u32::MAX;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowField {
    width: u32,
    height: u32,
    /// Cost from each cell to the goal (`UNREACHED` if there's no route). Needed to tell
    /// "no route" from "far away".
    cost: Vec<u32>,
    direction: Vec<u8>,
}

/// Each cell's kind of ground, on the grid padded with a border of impassable cells, so a
/// neighbour is a fixed index offset with no bounds check; plus the step cost of each kind
/// (`UNREACHED` where the class can't be). One byte per cell keeps the build in cache.
struct CellCosts {
    width: usize,
    height: usize,
    /// The padded width.
    stride: usize,
    kinds: Vec<u8>,
    orthogonal: [u32; BORDER + 1],
    diagonal: [u32; BORDER + 1],
    /// Index offset of each of `DIRECTIONS`.
    offsets: [isize; 8],
}

/// The kind index of the border: one past the real kinds, and impassable.
const BORDER: usize = GroundKind::COUNT;

impl CellCosts {
    #[allow(clippy::cast_possible_wrap, clippy::cast_possible_truncation)] // small values
    fn new(ground: &Grid<Ground>, costs: &StepCosts) -> CellCosts {
        let (width, height) = (ground.width() as usize, ground.height() as usize);
        let stride = width + 2;
        let mut kinds = vec![BORDER as u8; stride * (height + 2)];
        for (y, row) in ground.as_slice().chunks(width).enumerate() {
            let start = (y + 1) * stride + 1;
            for (k, g) in kinds[start..start + width].iter_mut().zip(row) {
                *k = g.kind() as u8;
            }
        }
        let table = |diagonal: bool| {
            let mut t = [UNREACHED; BORDER + 1];
            for kind in GroundKind::ALL {
                t[kind.index()] = costs.step(kind, diagonal).unwrap_or(UNREACHED);
            }
            t
        };
        CellCosts {
            width,
            height,
            stride,
            kinds,
            orthogonal: table(false),
            diagonal: table(true),
            offsets: DIRECTIONS.map(|(dx, dy)| dx as isize + dy as isize * stride as isize),
        }
    }

    fn padded_len(&self) -> usize {
        self.kinds.len()
    }

    /// The padded index of an (unpadded) cell.
    fn index(&self, cell: Cell) -> usize {
        (cell.y as usize + 1) * self.stride + cell.x as usize + 1
    }

    fn passable(&self, i: usize) -> bool {
        self.orthogonal[usize::from(self.kinds[i])] != UNREACHED
    }

    /// The neighbour of `i` in direction `k`. Only called for cells inside the border.
    fn neighbour(&self, i: usize, k: usize) -> usize {
        i.wrapping_add_signed(self.offsets[k])
    }

    /// Whether a move from `i` in direction `k` would cut a corner: for a diagonal, both
    /// cells beside the move must be passable.
    #[allow(clippy::cast_possible_wrap)] // map sides are at most 1,024 cells
    fn cuts_corner(&self, i: usize, k: usize) -> bool {
        if k.is_multiple_of(2) {
            return false;
        }
        let (dx, dy) = DIRECTIONS[k];
        let beside_x = i.wrapping_add_signed(dx as isize);
        let beside_y = i.wrapping_add_signed(dy as isize * self.stride as isize);
        !self.passable(beside_x) || !self.passable(beside_y)
    }

    fn step(&self, i: usize, k: usize) -> u32 {
        let kind = usize::from(self.kinds[i]);
        if k.is_multiple_of(2) {
            self.orthogonal[kind]
        } else {
            self.diagonal[kind]
        }
    }

    /// The padded indices of every cell inside the border, row by row.
    fn interior(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.height)
            .flat_map(move |y| (0..self.width).map(move |x| (y + 1) * self.stride + x + 1))
    }
}

impl FlowField {
    /// The field toward the nearest of `goals` over `ground`, for the class `costs`
    /// describe. A goal the class can't enter (a bridge that was blown after the order) is
    /// still a goal: agents gather next to it. Without goals, nothing has a route.
    pub fn build(goals: &[Cell], ground: &Grid<Ground>, costs: &StepCosts) -> FlowField {
        let cells = CellCosts::new(ground, costs);
        let mut seeds: Vec<usize> = goals.iter().map(|&g| cells.index(g)).collect();
        seeds.sort_unstable();
        seeds.dedup();
        let (padded, toward) = integrate(&cells, &seeds, costs.max_step());
        let direction = cells
            .interior()
            .map(|i| direction(&cells, &padded, &toward, i))
            .collect();
        let cost = cells.interior().map(|i| padded[i]).collect();
        FlowField {
            width: ground.width(),
            height: ground.height(),
            cost,
            direction,
        }
    }

    fn index(&self, cell: Cell) -> usize {
        debug_assert!(cell.x < self.width && cell.y < self.height);
        cell.y as usize * self.width as usize + cell.x as usize
    }

    /// `0..8` (into `DIRECTIONS`), `GOAL`, `NO_ROUTE` or `BLOCKED`.
    pub fn direction(&self, cell: Cell) -> u8 {
        self.direction[self.index(cell)]
    }

    /// Whether the goal can be reached from `cell`.
    pub fn has_route(&self, cell: Cell) -> bool {
        self.cost[self.index(cell)] != UNREACHED
    }

    /// The cost from `cell` to the goal, if there's a route.
    pub fn cost(&self, cell: Cell) -> Option<u32> {
        let c = self.cost[self.index(cell)];
        (c != UNREACHED).then_some(c)
    }

    /// The next cell on the way to the goal, if `cell` points somewhere.
    pub fn next(&self, cell: Cell) -> Option<Cell> {
        let d = self.direction(cell);
        let (dx, dy) = *DIRECTIONS.get(usize::from(d))?;
        Some(Cell {
            x: cell.x.checked_add_signed(dx)?,
            y: cell.y.checked_add_signed(dy)?,
        })
    }

    /// The directions, row by row (for tests and debug views).
    pub fn directions(&self) -> &[u8] {
        &self.direction
    }
}

/// Cost to the nearest goal from every (padded) cell, and the direction each cell was
/// reached from: Dial's algorithm, run outward from every goal at once. A move costs the step out of the cell
/// it starts in, so `cost[v] = cost[u] + step(v)`. A cell's direction is the one toward
/// the neighbour that last lowered its cost, which is the cheapest (on a tie, the first
/// found, in bucket and `DIRECTIONS` order).
#[allow(clippy::cast_possible_truncation)] // k < 8
fn integrate(cells: &CellCosts, goals: &[usize], max_step: u32) -> (Vec<u32>, Vec<u8>) {
    let mut cost = vec![UNREACHED; cells.padded_len()];
    let mut toward = vec![NO_ROUTE; cells.padded_len()];
    // A ring of buckets: every step is shorter than the ring, so a cell pushed while one
    // bucket is processed never lands in that bucket.
    let ring = max_step as usize + 1;
    let mut buckets: Vec<Vec<u32>> = vec![Vec::new(); ring];
    for &goal in goals {
        cost[goal] = 0;
        toward[goal] = GOAL;
        buckets[0].push(u32::try_from(goal).expect("grids have fewer than u32::MAX cells"));
    }
    let mut pending = goals.len();
    let mut d: u32 = 0;
    while pending > 0 {
        let slot = d as usize % ring;
        if buckets[slot].is_empty() {
            d += 1;
            continue;
        }
        let mut bucket = std::mem::take(&mut buckets[slot]);
        pending -= bucket.len();
        for &u in &bucket {
            let u = u as usize;
            if cost[u] != d {
                continue; // a stale entry: u was reached more cheaply since
            }
            for k in 0..DIRECTIONS.len() {
                let v = cells.neighbour(u, k);
                // Cheapest tests first: most neighbours are settled already.
                let before = cost[v];
                if before <= d {
                    continue;
                }
                let step = cells.step(v, k);
                if step == UNREACHED {
                    continue;
                }
                let Some(new) = d.checked_add(step) else {
                    continue;
                };
                if new < before && !cells.cuts_corner(u, k) {
                    cost[v] = new;
                    // From `v`, the way to the goal is back toward `u`.
                    toward[v] = ((k + 4) % 8) as u8;
                    buckets[new as usize % ring]
                        .push(u32::try_from(v).expect("grids have fewer than u32::MAX cells"));
                    pending += 1;
                }
            }
        }
        bucket.clear();
        buckets[slot] = bucket; // keeps its memory
        d += 1;
    }
    (cost, toward)
}

/// The direction of (padded) cell `i`.
fn direction(cells: &CellCosts, cost: &[u32], toward: &[u8], i: usize) -> u8 {
    if cost[i] == 0 && toward[i] == GOAL {
        GOAL
    } else if !cells.passable(i) {
        BLOCKED
    } else if cost[i] == UNREACHED {
        NO_ROUTE
    } else {
        toward[i]
    }
}
