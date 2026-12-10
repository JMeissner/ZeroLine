//! One flow field: for every cell of a rectangle (the map, or one chunk of it), the cheapest
//! way to a goal (one cell, or the nearest of several) for one movement class.
//!
//! A field over a chunk also starts from seeds outside it with a cost: the cells across its
//! border that lead on toward the goal, at their cost from the plan (`movement::route`). It
//! reads the ring of cells round the chunk (for corner cutting) but never enters it.
//!
//! Built with Dial's algorithm (a bucket queue over integer costs): near-linear time, and
//! its visiting order is fixed by bucket and insertion order, so it is deterministic without
//! comparing floats. Moves are 8-connected, with no corner cutting past a cell the class
//! can't enter.

use crate::core::grid::{Cell, CellRect, Grid};
use crate::map::{Ground, GroundKind};
use crate::movement::costs::StepCosts;

mod build;

pub use build::Build;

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
/// The cell's chunk has no field yet (`movement::route::Route`): wait.
pub const PENDING: u8 = 11;

const UNREACHED: u32 = u32::MAX;

/// Stored on the padded grid the build ran on, so finishing a build moves its arrays
/// rather than copying them (on a large map a copy alone would cost a tick's budget).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowField {
    /// The rectangle's first cell, and its size.
    origin: Cell,
    width: u32,
    height: u32,
    /// The padded width.
    stride: usize,
    /// Cost from each (padded) cell to the goal (`UNREACHED` if there's no route). Needed
    /// to tell "no route" from "far away".
    cost: Vec<u32>,
    direction: Vec<u8>,
}

/// Each cell's kind of ground, on the rectangle padded with a ring of cells, so a neighbour
/// is a fixed index offset with no bounds check; plus the step cost of each kind
/// (`UNREACHED` where the class can't be). Off the map the ring is impassable `BORDER`; on
/// the map (round a chunk) it holds the ground's kind plus `RING`: passable as that kind,
/// for corner cutting, but never stepped into. One byte per cell keeps the build in cache.
#[derive(Clone, Debug)]
struct CellCosts {
    /// The rectangle's first cell.
    origin: Cell,
    /// The padded width.
    stride: usize,
    kinds: Vec<u8>,
    orthogonal: [u32; KINDS],
    diagonal: [u32; KINDS],
    passable: [bool; KINDS],
    /// Index offset of each of `DIRECTIONS`.
    offsets: [isize; 8],
}

/// The kind index of the border: one past the real kinds, and impassable.
const BORDER: usize = GroundKind::COUNT;
/// Added to the kind of a ring cell on the map.
const RING: usize = BORDER + 1;
const KINDS: usize = 2 * RING;

impl CellCosts {
    #[allow(
        clippy::cast_possible_wrap,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )] // small values
    fn new(ground: &Grid<Ground>, costs: &StepCosts, rect: CellRect) -> CellCosts {
        let (width, height) = (
            (rect.max.x - rect.min.x + 1) as usize,
            (rect.max.y - rect.min.y + 1) as usize,
        );
        let stride = width + 2;
        let mut kinds = vec![BORDER as u8; stride * (height + 2)];
        let (map_w, map_h) = (i64::from(ground.width()), i64::from(ground.height()));
        let inside = |x: i64, y: i64| x >= 0 && y >= 0 && x < map_w && y < map_h;
        let cells = ground.as_slice();
        for py in 0..height + 2 {
            let y = i64::from(rect.min.y) + py as i64 - 1;
            let row = &mut kinds[py * stride..(py + 1) * stride];
            let ring_row = py == 0 || py == height + 1;
            for (px, k) in row.iter_mut().enumerate() {
                let x = i64::from(rect.min.x) + px as i64 - 1;
                if !inside(x, y) {
                    continue;
                }
                let kind = cells[(y * map_w + x) as usize].kind() as usize;
                let ring = ring_row || px == 0 || px == width + 1;
                *k = if ring { RING + kind } else { kind } as u8;
            }
        }
        let table = |diagonal: bool| {
            let mut t = [UNREACHED; KINDS];
            for kind in GroundKind::ALL {
                t[kind.index()] = costs.step(kind, diagonal).unwrap_or(UNREACHED);
            }
            t
        };
        let mut passable = [false; KINDS];
        for kind in GroundKind::ALL {
            let can = costs.passable(kind);
            passable[kind.index()] = can;
            passable[RING + kind.index()] = can;
        }
        CellCosts {
            origin: rect.min,
            stride,
            kinds,
            orthogonal: table(false),
            diagonal: table(true),
            passable,
            offsets: DIRECTIONS.map(|(dx, dy)| dx as isize + dy as isize * stride as isize),
        }
    }

    fn padded_len(&self) -> usize {
        self.kinds.len()
    }

    /// The padded index of a cell of the rectangle or of its ring.
    fn index(&self, cell: Cell) -> usize {
        (cell.y as usize + 1 - self.origin.y as usize) * self.stride + cell.x as usize + 1
            - self.origin.x as usize
    }

    fn passable(&self, i: usize) -> bool {
        self.passable[usize::from(self.kinds[i])]
    }

    /// The neighbour of `i` in direction `k`: past the padded grid's ends for some of a ring
    /// cell's (a huge or out-of-range index), wrapped to another ring cell for others.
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

    /// The field over `rect` from `seeds` (a cell of the rectangle or of its ring, and its
    /// cost), built at once.
    pub fn build_in(
        rect: CellRect,
        seeds: &[(Cell, u32)],
        ground: &Grid<Ground>,
        costs: &StepCosts,
    ) -> FlowField {
        let mut build = Build::start_in(rect, seeds, ground, costs);
        while !build.done() {
            build.advance(u32::MAX);
        }
        build.finish()
    }

    /// The rectangle the field covers.
    pub fn rect(&self) -> CellRect {
        CellRect {
            min: self.origin,
            max: Cell {
                x: self.origin.x + self.width - 1,
                y: self.origin.y + self.height - 1,
            },
        }
    }

    /// Whether `cell` is in the field's rectangle.
    pub fn contains(&self, cell: Cell) -> bool {
        cell.x >= self.origin.x
            && cell.y >= self.origin.y
            && cell.x - self.origin.x < self.width
            && cell.y - self.origin.y < self.height
    }

    fn index(&self, cell: Cell) -> usize {
        debug_assert!(
            cell.x >= self.origin.x
                && cell.y >= self.origin.y
                && cell.x - self.origin.x < self.width
                && cell.y - self.origin.y < self.height
        );
        (cell.y - self.origin.y) as usize * self.stride
            + self.stride
            + (cell.x - self.origin.x) as usize
            + 1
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
        let o = self.origin;
        (0..self.height)
            .flat_map(|y| {
                (0..self.width).map(move |x| Cell {
                    x: o.x + x,
                    y: o.y + y,
                })
            })
            .map(|c| self.direction(c))
            .collect()
    }
}
