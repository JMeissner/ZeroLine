//! Where one movement class can cross from chunk to chunk, and what crossing a chunk costs:
//! the graph a route's plan is searched on (`movement::route`).
//!
//! Along each edge between two chunks, a run of cell pairs the class can stand on, both
//! sides, is a crossing; one longer than `PIECE` cells is cut into pieces. Each crossing is
//! two nodes, one on each side, measured at the middle cell of its run. Within a chunk,
//! every node's cost to every other is a search over the chunk's cells (a step costs as in
//! a flow field: out of the cell it starts in); across a crossing, the step out of the
//! node's middle cell. Built once at load, and patched where the map changes: the edges a
//! change touches get their crossings again, and the chunks round it their costs.
//!
//! Node IDs are never reused: a crossing that changed gets new nodes, and the old ones stay
//! in `nodes` unlisted, so a plan made before the change still reads right for the nodes
//! that didn't change.

use crate::core::grid::{Cell, Grid};
use crate::map::Ground;
use crate::movement::chunks::{ChunkId, Chunks, Edge};
use crate::movement::costs::StepCosts;
use crate::movement::flow_field::Build;

/// The longest crossing, in cells: a longer run is cut.
pub const PIECE: usize = 16;
pub const UNREACHED: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NodeId(pub u32);

impl NodeId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// One side of a crossing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub chunk: ChunkId,
    /// Its run's cells, in order along the edge.
    pub cells: Vec<Cell>,
    /// The middle of the run: where its costs are measured.
    pub middle: Cell,
    /// The node across the edge.
    pub partner: NodeId,
    /// The step from `middle` across to the partner's middle.
    pub cross: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct ChunkNodes {
    nodes: Vec<NodeId>,
    /// `costs[i × n + j]`: from node `i`'s middle to node `j`'s, within the chunk.
    costs: Vec<u32>,
    /// Per node, from each cell of its run to every node's middle, within the chunk:
    /// `ways[i][c × n + j]` from cell `c` of node `i`'s run to node `j`'s middle.
    ways: Vec<Vec<u32>>,
}

#[derive(Clone, Debug)]
pub struct Crossings {
    chunks: Chunks,
    nodes: Vec<Node>,
    /// Per edge (`Chunks::edge_index`): its crossings' nodes, west or north side first.
    edges: Vec<Vec<(NodeId, NodeId)>>,
    by_chunk: Vec<ChunkNodes>,
}

/// What a map change means for the plans made before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repair {
    /// They still hold (nothing changed, or ways only got cheaper).
    PlansHold,
    /// A crossing came or went, or a way got dearer: make them again.
    Replan,
}

/// Whether any of `now` costs more than the same entry `was` (or the lengths differ).
fn dearer(now: &[u32], was: &[u32]) -> bool {
    now.len() != was.len() || now.iter().zip(was).any(|(n, w)| n > w)
}

/// A predecessor of a node in a plan's search: the node, and its cost to get there.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    pub from: NodeId,
    pub cost: u32,
}

impl Crossings {
    pub fn build(chunks: Chunks, ground: &Grid<Ground>, costs: &StepCosts) -> Crossings {
        let mut c = Crossings {
            chunks,
            nodes: Vec::new(),
            edges: vec![Vec::new(); chunks.edge_count()],
            by_chunk: vec![ChunkNodes::default(); chunks.count()],
        };
        for edge in chunks.edges() {
            let found = c.find(edge, ground, costs);
            c.edges[chunks.edge_index(edge)] = c.add(edge, found);
        }
        for chunk in chunks.ids() {
            c.by_chunk[chunk.index()] = c.measure(chunk, ground, costs);
        }
        c
    }

    /// After the ground changed over `area`: finds the crossings of the edges it touches
    /// again, and measures the chunks round it again. Whether plans made before still hold:
    /// not if a crossing came or went or a way within a chunk got dearer. Ways that only got
    /// cheaper leave a plan an upper bound of the costs, which is all a route needs not to
    /// loop (`route::Route::seeds`); it's only a little less direct until replanned.
    pub fn repair(
        &mut self,
        area: crate::core::grid::CellRect,
        ground: &Grid<Ground>,
        costs: &StepCosts,
    ) -> Repair {
        let chunks = self.chunks;
        let mut changed = false;
        for edge in chunks.edges_in(area) {
            let found = self.find(edge, ground, costs);
            let i = chunks.edge_index(edge);
            let same = found.len() == self.edges[i].len()
                && found.iter().zip(&self.edges[i]).all(|(f, &(a, b))| {
                    let (na, nb) = (&self.nodes[a.index()], &self.nodes[b.index()]);
                    f.0 == na.cells && f.1 == na.cross && f.2 == nb.cross
                });
            if !same {
                changed = true;
                self.edges[i] = self.add(edge, found);
            }
        }
        for chunk in chunks.near(area) {
            let measured = self.measure(chunk, ground, costs);
            let before = &self.by_chunk[chunk.index()];
            let dearer = measured.nodes != before.nodes
                || dearer(&measured.costs, &before.costs)
                || measured
                    .ways
                    .iter()
                    .zip(&before.ways)
                    .any(|(now, was)| dearer(now, was));
            changed |= dearer;
            self.by_chunk[chunk.index()] = measured;
        }
        if changed {
            Repair::Replan
        } else {
            Repair::PlansHold
        }
    }

    pub fn chunks(&self) -> &Chunks {
        &self.chunks
    }

    /// How many node IDs there have been: the length a plan's costs need.
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.index()]
    }

    /// A chunk's nodes (the near side of each crossing on its edges).
    pub fn nodes_of(&self, chunk: ChunkId) -> &[NodeId] {
        &self.by_chunk[chunk.index()].nodes
    }

    /// From each cell of a node's run to the middle of each node of its chunk, within the
    /// chunk (`UNREACHED` if it can't get there): the chunk's nodes, and per cell of the
    /// run, a row of costs in their order.
    pub fn ways_from(&self, node: NodeId) -> (&[NodeId], std::slice::Chunks<'_, u32>) {
        let within = &self.by_chunk[self.nodes[node.index()].chunk.index()];
        let n = within.nodes.len().max(1);
        match within.nodes.iter().position(|&x| x == node) {
            Some(i) => (&within.nodes, within.ways[i].chunks(n)),
            None => (&[], [].chunks(1)),
        }
    }

    /// Every way into `to` (a node of its chunk): from the other nodes of its chunk, and
    /// across from its partner.
    pub fn ways_into(&self, to: NodeId) -> impl Iterator<Item = Way> + '_ {
        let node = &self.nodes[to.index()];
        let within = &self.by_chunk[node.chunk.index()];
        let n = within.nodes.len();
        let j = within.nodes.iter().position(|&x| x == to);
        let inside = j.into_iter().flat_map(move |j| {
            within
                .nodes
                .iter()
                .enumerate()
                .filter(move |&(i, _)| i != j)
                .map(move |(i, &from)| Way {
                    from,
                    cost: within.costs[i * n + j],
                })
                .filter(|w| w.cost != UNREACHED)
        });
        let partner = node.partner;
        let across = Way {
            from: partner,
            cost: self.nodes[partner.index()].cross,
        };
        inside.chain(std::iter::once(across))
    }

    /// The crossings along an edge: each run's cells on both sides and the two steps across.
    #[allow(clippy::type_complexity)]
    fn find(
        &self,
        edge: Edge,
        ground: &Grid<Ground>,
        costs: &StepCosts,
    ) -> Vec<(Vec<Cell>, u32, u32, Vec<Cell>)> {
        let open = |c: Cell| costs.passable(ground.get(c).kind());
        let mut runs: Vec<Vec<(Cell, Cell)>> = Vec::new();
        let mut run: Vec<(Cell, Cell)> = Vec::new();
        for (a, b) in self.chunks.pairs(edge) {
            if open(a) && open(b) {
                run.push((a, b));
                if run.len() == PIECE {
                    runs.push(std::mem::take(&mut run));
                }
            } else if !run.is_empty() {
                runs.push(std::mem::take(&mut run));
            }
        }
        if !run.is_empty() {
            runs.push(run);
        }
        let step = |c: Cell| {
            costs
                .step(ground.get(c).kind(), false)
                .expect("a crossing's cells are passable")
        };
        runs.into_iter()
            .map(|run| {
                let (a, b): (Vec<Cell>, Vec<Cell>) = run.into_iter().unzip();
                let m = a.len() / 2;
                (a.clone(), step(a[m]), step(b[m]), b)
            })
            .collect()
    }

    /// Adds the nodes of an edge's crossings.
    #[allow(clippy::cast_possible_truncation)] // far fewer than u32::MAX nodes
    fn add(
        &mut self,
        edge: Edge,
        found: Vec<(Vec<Cell>, u32, u32, Vec<Cell>)>,
    ) -> Vec<(NodeId, NodeId)> {
        let (west, east) = self.chunks.sides(edge);
        found
            .into_iter()
            .map(|(a, cross_a, cross_b, b)| {
                let (ia, ib) = (
                    NodeId(self.nodes.len() as u32),
                    NodeId(self.nodes.len() as u32 + 1),
                );
                let middle = |cells: &[Cell]| cells[cells.len() / 2];
                self.nodes.push(Node {
                    chunk: west,
                    middle: middle(&a),
                    cells: a,
                    partner: ib,
                    cross: cross_a,
                });
                self.nodes.push(Node {
                    chunk: east,
                    middle: middle(&b),
                    cells: b,
                    partner: ia,
                    cross: cross_b,
                });
                (ia, ib)
            })
            .collect()
    }

    /// A chunk's nodes, from the crossings on its four edges, and their costs to each other.
    fn measure(&self, chunk: ChunkId, ground: &Grid<Ground>, costs: &StepCosts) -> ChunkNodes {
        let mut nodes: Vec<NodeId> = self
            .chunks
            .edges_of(chunk)
            .flat_map(|e| &self.edges[self.chunks.edge_index(e)])
            .flat_map(|&(a, b)| [a, b])
            .filter(|&id| self.nodes[id.index()].chunk == chunk)
            .collect();
        nodes.sort_unstable();
        let n = nodes.len();
        let mut table = vec![UNREACHED; n * n];
        let mut ways: Vec<Vec<u32>> = nodes
            .iter()
            .map(|id| vec![UNREACHED; self.nodes[id.index()].cells.len() * n])
            .collect();
        let rect = self.chunks.rect(chunk);
        if let Some((straight, diagonal)) = uniform(rect, ground, costs) {
            // Every cell the same: the cost between two is the 8-way distance.
            let between = |a: Cell, b: Cell| {
                let (dx, dy) = (a.x.abs_diff(b.x), a.y.abs_diff(b.y));
                diagonal * dx.min(dy) + straight * (dx.max(dy) - dx.min(dy))
            };
            for (j, &to) in nodes.iter().enumerate() {
                let at = self.nodes[to.index()].middle;
                for (i, &from) in nodes.iter().enumerate() {
                    let node = &self.nodes[from.index()];
                    table[i * n + j] = between(node.middle, at);
                    for (c, &cell) in node.cells.iter().enumerate() {
                        ways[i][c * n + j] = between(cell, at);
                    }
                }
            }
            return ChunkNodes {
                nodes,
                costs: table,
                ways,
            };
        }
        // One build, started again from each node's middle.
        let mut search: Option<Build> = None;
        for (j, &to) in nodes.iter().enumerate() {
            let seeds = [(self.nodes[to.index()].middle, 0)];
            let field = match search.as_mut() {
                Some(b) => {
                    b.restart(&seeds);
                    b
                }
                None => search.insert(Build::start_in(rect, &seeds, ground, costs)),
            };
            field.complete();
            for (i, &from) in nodes.iter().enumerate() {
                let node = &self.nodes[from.index()];
                table[i * n + j] = field.cost_at(node.middle).unwrap_or(UNREACHED);
                for (c, &cell) in node.cells.iter().enumerate() {
                    ways[i][c * n + j] = field.cost_at(cell).unwrap_or(UNREACHED);
                }
            }
        }
        ChunkNodes {
            nodes,
            costs: table,
            ways,
        }
    }
}

/// The straight and diagonal step, if every cell of `rect` costs the same and the class can
/// stand on all of them.
fn uniform(
    rect: crate::core::grid::CellRect,
    ground: &Grid<Ground>,
    costs: &StepCosts,
) -> Option<(u32, u32)> {
    let first = ground.get(rect.min).kind();
    let steps = |kind| Some((costs.step(kind, false)?, costs.step(kind, true)?));
    let want = steps(first)?;
    let width = ground.width() as usize;
    let cells = ground.as_slice();
    for y in rect.min.y..=rect.max.y {
        let row = y as usize * width;
        for g in &cells[row + rect.min.x as usize..=row + rect.max.x as usize] {
            let kind = g.kind();
            if kind != first && steps(kind) != Some(want) {
                return None;
            }
        }
    }
    Some(want)
}
