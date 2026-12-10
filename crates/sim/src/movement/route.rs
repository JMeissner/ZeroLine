//! A route: the way to one goal for one movement class, in two layers.
//!
//! - The **plan**: every crossing's cost to the goal (`Crossings`), searched outward from
//!   the goal over the crossings, a few thousand nodes rather than a million cells. The
//!   chunks with a goal cell first measure their crossings' cost to it over their cells.
//! - **Fine fields**, one per chunk, built only where squads stand (and the chunks they head
//!   into): a flow field over the chunk's cells, from its goal cells and from the cells
//!   across each crossing that leads on, at the crossing's cost from the plan. A crossing
//!   leads on from a chunk when its far side is nearer the goal than its near side, so a
//!   soldier never crosses one back the way it came.
//!
//! On a map of one chunk (`chunks::WHOLE`) there are no crossings: the fine field is the
//! exact field over the whole map. On a large map a path can be a little longer than the
//! exact one: it crosses each edge within a crossing's run, at the run's cost.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use crate::core::grid::{Cell, Grid};
use crate::map::Ground;
use crate::movement::chunks::{ChunkId, Chunks};
use crate::movement::costs::StepCosts;
use crate::movement::crossings::{Crossings, NodeId, UNREACHED};
use crate::movement::flow_field::{DIRECTIONS, FlowField, GOAL, PENDING};

#[derive(Clone, Debug)]
pub struct Route {
    goals: Vec<Cell>,
    /// The chunks with a goal cell, in order.
    goal_chunks: Vec<ChunkId>,
    /// Each node's cost to the goal (`UNREACHED` past the end: a node newer than the plan).
    plan: Vec<u32>,
    /// Per chunk, its fine field once built.
    fine: Vec<Option<FlowField>>,
    /// The chunks with a fine field, in order.
    built: Vec<ChunkId>,
}

impl Route {
    /// A route to `goals` with its plan made and no fine fields yet; and the work it took
    /// (cells searched, nodes settled and ways tried).
    pub fn new(
        goals: Vec<Cell>,
        ground: &Grid<Ground>,
        costs: &StepCosts,
        crossings: &Crossings,
    ) -> (Route, u32) {
        let mut route = Route {
            goal_chunks: chunks_of(&goals, crossings.chunks()),
            goals,
            plan: Vec::new(),
            fine: vec![None; crossings.chunks().count()],
            built: Vec::new(),
        };
        let work = route.replan(ground, costs, crossings);
        (route, work)
    }

    /// Makes the plan again (the crossings changed); the fine fields stay until rebuilt.
    pub fn replan(
        &mut self,
        ground: &Grid<Ground>,
        costs: &StepCosts,
        crossings: &Crossings,
    ) -> u32 {
        let (plan, work) = search(&self.goals, ground, costs, crossings);
        self.plan = plan;
        work
    }

    /// Sets the goal cells (a building's doors or a zone's cells change with the map).
    pub fn aim(&mut self, goals: Vec<Cell>, chunks: &Chunks) {
        if goals != self.goals {
            self.goal_chunks = chunks_of(&goals, chunks);
            self.goals = goals;
        }
    }

    fn cost(&self, node: NodeId) -> u32 {
        self.plan.get(node.index()).copied().unwrap_or(UNREACHED)
    }

    /// Whether crossing from `node` (in its chunk) to its partner leads on toward the goal.
    fn leads_on(&self, node: NodeId, crossings: &Crossings) -> bool {
        self.cost(crossings.node(node).partner) < self.cost(node)
    }

    /// Where a chunk's fine field starts: the goal cells in it or round it, at 0, and the
    /// cells across each crossing that leads on, each at its cheapest way on: to a node of
    /// the far chunk, plus that node's cost. That's never less than the far chunk's own
    /// field there (which reaches every node at most at its plan's cost), so a soldier's
    /// cost to go falls with every step, across chunks too: a route can't loop.
    pub fn seeds(&self, chunk: ChunkId, crossings: &Crossings) -> Vec<(Cell, u32)> {
        let r = crossings.chunks().rect(chunk);
        let near = |c: &Cell| {
            c.x + 1 >= r.min.x && c.x <= r.max.x + 1 && c.y + 1 >= r.min.y && c.y <= r.max.y + 1
        };
        let mut seeds: Vec<(Cell, u32)> = self
            .goals
            .iter()
            .filter(|c| near(c))
            .map(|&c| (c, 0))
            .collect();
        for &node in crossings.nodes_of(chunk) {
            if !self.leads_on(node, crossings) {
                continue;
            }
            let partner = crossings.node(node).partner;
            let (nodes, rows) = crossings.ways_from(partner);
            for (&cell, row) in crossings.node(partner).cells.iter().zip(rows) {
                let best = nodes
                    .iter()
                    .zip(row)
                    .filter(|&(_, &way)| way != UNREACHED)
                    .map(|(&n, &way)| way.saturating_add(self.cost(n)))
                    .min()
                    .unwrap_or(UNREACHED);
                if best != UNREACHED {
                    seeds.push((cell, best));
                }
            }
        }
        seeds
    }

    /// The chunks a chunk's fine field leads into: worth building before a soldier
    /// crosses.
    pub fn onward(&self, chunk: ChunkId, crossings: &Crossings) -> Vec<ChunkId> {
        let mut out: Vec<ChunkId> = crossings
            .nodes_of(chunk)
            .iter()
            .filter(|&&n| self.leads_on(n, crossings))
            .map(|&n| crossings.node(crossings.node(n).partner).chunk)
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The chunks with a goal cell, in order.
    pub fn goal_chunks(&self) -> &[ChunkId] {
        &self.goal_chunks
    }

    pub fn fine(&self, chunk: ChunkId) -> Option<&FlowField> {
        self.fine.get(chunk.index()).and_then(Option::as_ref)
    }

    pub fn set_fine(&mut self, chunk: ChunkId, field: FlowField) {
        self.fine[chunk.index()] = Some(field);
        if let Err(i) = self.built.binary_search(&chunk) {
            self.built.insert(i, chunk);
        }
    }

    pub fn drop_fine(&mut self, chunk: ChunkId) {
        self.fine[chunk.index()] = None;
        if let Ok(i) = self.built.binary_search(&chunk) {
            self.built.remove(i);
        }
    }

    /// The chunks with a fine field, in order.
    pub fn built(&self) -> &[ChunkId] {
        &self.built
    }

    /// How many fine fields it has.
    pub fn fine_count(&self) -> usize {
        self.built.len()
    }

    pub fn view<'a>(&'a self, chunks: &'a Chunks) -> RouteView<'a> {
        RouteView {
            route: self,
            chunks,
        }
    }
}

/// The chunks of `cells`, in order.
fn chunks_of(cells: &[Cell], chunks: &Chunks) -> Vec<ChunkId> {
    let mut out: Vec<ChunkId> = cells.iter().map(|&c| chunks.of(c)).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The plan: every node's cost to the nearest goal cell.
fn search(
    goals: &[Cell],
    ground: &Grid<Ground>,
    costs: &StepCosts,
    crossings: &Crossings,
) -> (Vec<u32>, u32) {
    let chunks = crossings.chunks();
    let mut plan = vec![UNREACHED; crossings.node_count()];
    let mut queue: BinaryHeap<Reverse<(u32, u32)>> = BinaryHeap::new();
    let mut work: u32 = 0;
    let mut by_chunk: BTreeMap<ChunkId, Vec<(Cell, u32)>> = BTreeMap::new();
    for &g in goals {
        by_chunk.entry(chunks.of(g)).or_default().push((g, 0));
    }
    for (chunk, seeds) in by_chunk {
        let nodes = crossings.nodes_of(chunk);
        if nodes.is_empty() {
            continue;
        }
        let field = FlowField::build_in(chunks.rect(chunk), &seeds, ground, costs);
        work = work.saturating_add(chunks.area(chunk));
        for &n in nodes {
            if let Some(c) = field.cost(crossings.node(n).middle)
                && c < plan[n.index()]
            {
                plan[n.index()] = c;
                queue.push(Reverse((c, n.0)));
            }
        }
    }
    while let Some(Reverse((d, n))) = queue.pop() {
        work = work.saturating_add(1);
        if d != plan[n as usize] {
            continue;
        }
        for way in crossings.ways_into(NodeId(n)) {
            work = work.saturating_add(1);
            let to = d.saturating_add(way.cost);
            if to < plan[way.from.index()] {
                plan[way.from.index()] = to;
                queue.push(Reverse((to, way.from.0)));
            }
        }
    }
    (plan, work)
}

/// A route as steering reads it: each cell's direction from its chunk's fine field.
#[derive(Clone, Copy, Debug)]
pub struct RouteView<'a> {
    route: &'a Route,
    chunks: &'a Chunks,
}

impl RouteView<'_> {
    /// `0..8` (into `DIRECTIONS`), `GOAL`, `NO_ROUTE`, `BLOCKED`, or `PENDING` if the
    /// cell's chunk has no fine field yet.
    pub fn direction(self, cell: Cell) -> u8 {
        self.route
            .fine(self.chunks.of(cell))
            .map_or(PENDING, |f| f.direction(cell))
    }

    /// The next cell on the way to the goal, if `cell` points somewhere.
    pub fn next(self, cell: Cell) -> Option<Cell> {
        let (dx, dy) = *DIRECTIONS.get(usize::from(self.direction(cell)))?;
        Some(Cell {
            x: cell.x.checked_add_signed(dx)?,
            y: cell.y.checked_add_signed(dy)?,
        })
    }

    /// Up to `steps` cells along the route from `from`: the cell it got to, and whether
    /// that's a goal cell. It stops at a cell with no way on, or after stepping into a
    /// chunk with no fine field yet.
    pub fn ahead(self, from: Cell, steps: u32) -> (Cell, bool) {
        let mut cell = from;
        let mut field = self.route.fine(self.chunks.of(from));
        for _ in 0..steps {
            let Some(here) = field else {
                break;
            };
            let Some(&(dx, dy)) = DIRECTIONS.get(usize::from(here.direction(cell))) else {
                break;
            };
            let (Some(x), Some(y)) = (cell.x.checked_add_signed(dx), cell.y.checked_add_signed(dy))
            else {
                break;
            };
            let next = Cell { x, y };
            if !here.contains(next) {
                field = self.route.fine(self.chunks.of(next));
            }
            cell = next;
            if field.is_some_and(|f| f.direction(next) == GOAL) {
                return (next, true);
            }
        }
        (cell, false)
    }

    /// Whether the goal can be reached from `cell` (assumed so where there's no fine field
    /// yet).
    pub fn has_route(self, cell: Cell) -> bool {
        self.route
            .fine(self.chunks.of(cell))
            .is_none_or(|f| f.has_route(cell))
    }
}
