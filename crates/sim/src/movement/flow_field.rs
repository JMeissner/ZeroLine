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

/// Stored on the padded grid the build ran on, so finishing a build moves its arrays
/// rather than copying them (on a large map a copy alone would cost a tick's budget).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowField {
    width: u32,
    height: u32,
    /// The padded width.
    stride: usize,
    /// Cost from each (padded) cell to the goal (`UNREACHED` if there's no route). Needed
    /// to tell "no route" from "far away".
    cost: Vec<u32>,
    direction: Vec<u8>,
}

/// Each cell's kind of ground, on the grid padded with a border of impassable cells, so a
/// neighbour is a fixed index offset with no bounds check; plus the step cost of each kind
/// (`UNREACHED` where the class can't be). One byte per cell keeps the build in cache.
#[derive(Clone, Debug)]
struct CellCosts {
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
    #[allow(clippy::cast_possible_wrap)] // map sides are at most 1,536 cells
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
}

impl FlowField {
    /// The field toward the nearest of `goals` over `ground`, for the class `costs`
    /// describe. A goal the class can't enter (a bridge that was blown after the order) is
    /// still a goal: agents gather next to it. Without goals, nothing has a route.
    pub fn build(goals: &[Cell], ground: &Grid<Ground>, costs: &StepCosts) -> FlowField {
        let mut build = Build::start(goals, ground, costs);
        while !build.done() {
            build.advance(u32::MAX);
        }
        build.finish()
    }

    fn index(&self, cell: Cell) -> usize {
        debug_assert!(cell.x < self.width && cell.y < self.height);
        (cell.y as usize + 1) * self.stride + cell.x as usize + 1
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
    pub fn directions(&self) -> Vec<u8> {
        (0..self.height)
            .flat_map(|y| (0..self.width).map(move |x| Cell { x, y }))
            .map(|c| self.direction(c))
            .collect()
    }
}

/// A field being built, which can stop after any cell and go on later (a build on a large
/// map is spread over several ticks). Dial's algorithm, run outward from every goal at
/// once: a move costs the step out of the cell it starts in, so `cost[v] = cost[u] +
/// step(v)`. A cell's direction is the one toward the neighbour that last lowered its cost,
/// which is the cheapest (on a tie, the first found, in bucket and `DIRECTIONS` order).
/// Stopping and going on doesn't change that order, so the field is the same however the
/// work is cut.
#[derive(Clone, Debug)]
pub struct Build {
    width: u32,
    height: u32,
    cells: CellCosts,
    /// Cost to the nearest goal from every (padded) cell so far.
    cost: Vec<u32>,
    toward: Vec<u8>,
    /// A ring of buckets: every step is shorter than the ring, so a cell pushed while one
    /// bucket is processed never lands in that bucket.
    buckets: Vec<Vec<u32>>,
    /// The bucket being processed (taken out of the ring), and how far into it.
    current: Vec<u32>,
    at: usize,
    /// Cells waiting in the ring.
    pending: usize,
    d: u32,
}

impl Build {
    #[allow(clippy::cast_possible_truncation)] // grids have fewer than u32::MAX cells
    pub fn start(goals: &[Cell], ground: &Grid<Ground>, costs: &StepCosts) -> Build {
        let cells = CellCosts::new(ground, costs);
        let mut seeds: Vec<usize> = goals.iter().map(|&g| cells.index(g)).collect();
        seeds.sort_unstable();
        seeds.dedup();
        let mut cost = vec![UNREACHED; cells.padded_len()];
        // A cell's direction as it will be read: `BLOCKED` where the class can't be (never
        // reached), `NO_ROUTE` until reached, `GOAL` at the goals.
        let toward: Vec<u8> = (0..cells.padded_len())
            .map(|i| if cells.passable(i) { NO_ROUTE } else { BLOCKED })
            .collect();
        let mut toward = toward;
        let ring = costs.max_step() as usize + 1;
        let mut buckets: Vec<Vec<u32>> = vec![Vec::new(); ring];
        for &goal in &seeds {
            cost[goal] = 0;
            toward[goal] = GOAL;
            buckets[0].push(goal as u32);
        }
        Build {
            width: ground.width(),
            height: ground.height(),
            cells,
            cost,
            toward,
            buckets,
            current: Vec::new(),
            at: 0,
            pending: seeds.len(),
            d: 0,
        }
    }

    /// Whether every cell has its cost.
    pub fn done(&self) -> bool {
        self.pending == 0 && self.at >= self.current.len()
    }

    /// Settles cells until done or `budget` of them were taken from the queue; returns how
    /// many were.
    #[allow(clippy::cast_possible_truncation)] // k < 8; grids have fewer than u32::MAX cells
    pub fn advance(&mut self, budget: u32) -> u32 {
        let ring = self.buckets.len();
        let mut work = 0;
        loop {
            if self.at < self.current.len() {
                if work >= budget {
                    return work;
                }
                let u = self.current[self.at] as usize;
                self.at += 1;
                work += 1;
                let d = self.d;
                if self.cost[u] != d {
                    continue; // a stale entry: u was reached more cheaply since
                }
                for k in 0..DIRECTIONS.len() {
                    let v = self.cells.neighbour(u, k);
                    // Cheapest tests first: most neighbours are settled already.
                    let before = self.cost[v];
                    if before <= d {
                        continue;
                    }
                    let step = self.cells.step(v, k);
                    if step == UNREACHED {
                        continue;
                    }
                    let Some(new) = d.checked_add(step) else {
                        continue;
                    };
                    if new < before && !self.cells.cuts_corner(u, k) {
                        self.cost[v] = new;
                        // From `v`, the way to the goal is back toward `u`.
                        self.toward[v] = ((k + 4) % 8) as u8;
                        self.buckets[new as usize % ring].push(v as u32);
                        self.pending += 1;
                    }
                }
                continue;
            }
            if !self.current.is_empty() {
                // The bucket is done: give it back to the ring (it keeps its memory).
                let mut bucket = std::mem::take(&mut self.current);
                bucket.clear();
                self.buckets[self.d as usize % ring] = bucket;
                self.at = 0;
                self.d += 1;
            }
            if self.pending == 0 {
                return work;
            }
            let slot = self.d as usize % ring;
            if self.buckets[slot].is_empty() {
                self.d += 1;
                continue;
            }
            self.current = std::mem::take(&mut self.buckets[slot]);
            self.pending -= self.current.len();
            self.at = 0;
        }
    }

    /// The field, once `done`.
    pub fn finish(self) -> FlowField {
        debug_assert!(self.done());
        FlowField {
            width: self.width,
            height: self.height,
            stride: self.cells.stride,
            cost: self.cost,
            direction: self.toward,
        }
    }
}
