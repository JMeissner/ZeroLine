//! Building a flow field: Dial's algorithm, which can stop after any cell and go on later.

use crate::core::grid::{Cell, CellRect, Grid};
use crate::map::Ground;
use crate::movement::costs::StepCosts;
use crate::movement::flow_field::{
    BLOCKED, CellCosts, DIRECTIONS, FlowField, GOAL, NO_ROUTE, UNREACHED,
};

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
    /// Seeds not in the ring yet, cheapest first: `(cost, padded index)`. A seed goes in
    /// when its cost comes within the ring's reach of `d`.
    seeds: Vec<(u32, u32)>,
    next_seed: usize,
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
    /// The build over the whole map toward `goals`.
    pub fn start(goals: &[Cell], ground: &Grid<Ground>, costs: &StepCosts) -> Build {
        let whole = CellRect {
            min: Cell { x: 0, y: 0 },
            max: Cell {
                x: ground.width() - 1,
                y: ground.height() - 1,
            },
        };
        let seeds: Vec<(Cell, u32)> = goals.iter().map(|&g| (g, 0)).collect();
        Build::start_in(whole, &seeds, ground, costs)
    }

    /// The build over `rect` from `seeds`: cells of the rectangle or of the ring round it,
    /// each with its cost to the goal (0 for a goal).
    #[allow(clippy::cast_possible_truncation)] // grids have fewer than u32::MAX cells
    pub fn start_in(
        rect: CellRect,
        seeds: &[(Cell, u32)],
        ground: &Grid<Ground>,
        costs: &StepCosts,
    ) -> Build {
        let cells = CellCosts::new(ground, costs, rect);
        let ring = costs.max_step() as usize + 1;
        let mut build = Build {
            width: rect.max.x - rect.min.x + 1,
            height: rect.max.y - rect.min.y + 1,
            cost: Vec::new(),
            toward: Vec::new(),
            cells,
            buckets: vec![Vec::new(); ring],
            current: Vec::new(),
            at: 0,
            pending: 0,
            d: 0,
            seeds: Vec::new(),
            next_seed: 0,
        };
        build.restart(seeds);
        build
    }

    /// Starts again over the same rectangle from other seeds, keeping its memory.
    #[allow(clippy::cast_possible_truncation)] // grids have fewer than u32::MAX cells
    pub fn restart(&mut self, seeds: &[(Cell, u32)]) {
        let cells = &self.cells;
        // The cheapest seed per cell, cheapest first, ties in index order.
        let mut by_cell: Vec<(u32, u32)> = seeds
            .iter()
            .map(|&(c, cost)| (cells.index(c) as u32, cost))
            .collect();
        by_cell.sort_unstable();
        by_cell.dedup_by_key(|s| s.0);
        self.seeds.clear();
        self.seeds.extend(by_cell.into_iter().map(|(i, c)| (c, i)));
        self.seeds.sort_unstable();
        // A cell's direction as it will be read: `BLOCKED` where the class can't be (never
        // reached), `NO_ROUTE` until reached, `GOAL` at the goals.
        self.toward.clear();
        self.toward.extend(
            (0..cells.padded_len()).map(|i| if cells.passable(i) { NO_ROUTE } else { BLOCKED }),
        );
        self.cost.clear();
        self.cost.resize(cells.padded_len(), UNREACHED);
        for bucket in &mut self.buckets {
            bucket.clear();
        }
        self.current.clear();
        self.at = 0;
        self.pending = 0;
        self.next_seed = 0;
        self.d = self.seeds.first().map_or(0, |s| s.0);
        self.admit();
    }

    /// Runs to the end.
    pub fn complete(&mut self) {
        while !self.done() {
            self.advance(u32::MAX);
        }
    }

    /// A cell's cost so far (its cost to the goal once `done`), if it has one.
    pub fn cost_at(&self, cell: Cell) -> Option<u32> {
        let c = self.cost[self.cells.index(cell)];
        (c != UNREACHED).then_some(c)
    }

    /// Puts the seeds whose cost is within the ring's reach of `d` into the ring.
    #[allow(clippy::cast_possible_truncation)] // grids have fewer than u32::MAX cells
    fn admit(&mut self) {
        let reach = u64::from(self.d) + self.buckets.len() as u64;
        while let Some(&(cost, i)) = self.seeds.get(self.next_seed) {
            if u64::from(cost) >= reach {
                break;
            }
            self.next_seed += 1;
            let i = i as usize;
            if cost < self.cost[i] {
                self.cost[i] = cost;
                self.toward[i] = GOAL;
                let ring = self.buckets.len();
                self.buckets[cost as usize % ring].push(i as u32);
                self.pending += 1;
            }
        }
    }

    /// Whether every cell has its cost.
    pub fn done(&self) -> bool {
        self.pending == 0 && self.at >= self.current.len() && self.next_seed == self.seeds.len()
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
                    // Cheapest tests first: most neighbours are settled already. A seed in
                    // the ring has neighbours off the padded grid (and ring cells, which are
                    // never stepped into).
                    let Some(&before) = self.cost.get(v) else {
                        continue;
                    };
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
                self.admit();
            }
            if self.pending == 0 {
                // Nothing in the ring: on to the next seed, if any.
                let Some(&(cost, _)) = self.seeds.get(self.next_seed) else {
                    return work;
                };
                self.d = self.d.max(cost);
                self.admit();
                continue;
            }
            let slot = self.d as usize % ring;
            if self.buckets[slot].is_empty() {
                self.d += 1;
                self.admit();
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
            origin: self.cells.origin,
            width: self.width,
            height: self.height,
            stride: self.cells.stride,
            cost: self.cost,
            direction: self.toward,
        }
    }
}
