//! The map cut into chunks for paths (`movement::route`): squares of `SIZE` cells, the last
//! row and column cut short at the map's edge. A map of at most `WHOLE` cells (River town)
//! is one chunk: its fields cover the whole map, exact, as before chunks.

use crate::core::grid::{Cell, CellRect};

/// A chunk's side, in cells (32 m at 2 m cells). Smaller chunks have fewer crossings each,
/// so measuring them at load is quicker (Hochdorf: about 0.15 s a class), and their fine
/// fields are quicker to build; larger ones make shorter plans.
pub const SIZE: u32 = 16;
/// A map of at most this many cells is one chunk.
pub const WHOLE: u32 = 1 << 16;

/// A chunk: its index, row by row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChunkId(pub u32);

impl ChunkId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// Which side of a chunk an edge is: the one between it and the next chunk east, or south.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Edge {
    East { col: u32, row: u32 },
    South { col: u32, row: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chunks {
    /// The map, in cells.
    width: u32,
    height: u32,
    /// A chunk, in cells (the last ones may be smaller).
    size_x: u32,
    size_y: u32,
    cols: u32,
    rows: u32,
}

impl Chunks {
    /// The chunks of a `width × height` map.
    pub fn new(width: u32, height: u32) -> Chunks {
        if u64::from(width) * u64::from(height) <= u64::from(WHOLE) {
            Chunks::sized(width, height, width, height)
        } else {
            Chunks::sized(width, height, SIZE, SIZE)
        }
    }

    /// Chunks of `size_x × size_y` cells (for tests, on small maps).
    pub fn sized(width: u32, height: u32, size_x: u32, size_y: u32) -> Chunks {
        Chunks {
            width,
            height,
            size_x,
            size_y,
            cols: width.div_ceil(size_x),
            rows: height.div_ceil(size_y),
        }
    }

    pub fn count(&self) -> usize {
        (self.cols * self.rows) as usize
    }

    pub fn ids(&self) -> impl Iterator<Item = ChunkId> {
        (0..self.cols * self.rows).map(ChunkId)
    }

    /// The chunk a cell is in.
    pub fn of(&self, cell: Cell) -> ChunkId {
        ChunkId((cell.y / self.size_y) * self.cols + cell.x / self.size_x)
    }

    fn at(&self, col: u32, row: u32) -> ChunkId {
        ChunkId(row * self.cols + col)
    }

    /// A chunk's cells.
    pub fn rect(&self, chunk: ChunkId) -> CellRect {
        let (col, row) = (chunk.0 % self.cols, chunk.0 / self.cols);
        let min = Cell {
            x: col * self.size_x,
            y: row * self.size_y,
        };
        CellRect {
            min,
            max: Cell {
                x: (min.x + self.size_x).min(self.width) - 1,
                y: (min.y + self.size_y).min(self.height) - 1,
            },
        }
    }

    /// The cells in a chunk.
    pub fn area(&self, chunk: ChunkId) -> u32 {
        let r = self.rect(chunk);
        (r.max.x - r.min.x + 1) * (r.max.y - r.min.y + 1)
    }

    /// Every edge between two chunks: east edges row by row, then south edges.
    pub fn edges(&self) -> impl Iterator<Item = Edge> + '_ {
        let east = (0..self.rows).flat_map(move |row| {
            (0..self.cols.saturating_sub(1)).map(move |col| Edge::East { col, row })
        });
        let south = (0..self.rows.saturating_sub(1))
            .flat_map(move |row| (0..self.cols).map(move |col| Edge::South { col, row }));
        east.chain(south)
    }

    /// An edge's index among `edges`.
    pub fn edge_index(&self, edge: Edge) -> usize {
        let east = self.rows * self.cols.saturating_sub(1);
        (match edge {
            Edge::East { col, row } => row * (self.cols - 1) + col,
            Edge::South { col, row } => east + row * self.cols + col,
        }) as usize
    }

    pub fn edge_count(&self) -> usize {
        (self.rows * self.cols.saturating_sub(1) + self.rows.saturating_sub(1) * self.cols) as usize
    }

    /// The two chunks an edge lies between: the west or north one first.
    pub fn sides(&self, edge: Edge) -> (ChunkId, ChunkId) {
        match edge {
            Edge::East { col, row } => (self.at(col, row), self.at(col + 1, row)),
            Edge::South { col, row } => (self.at(col, row), self.at(col, row + 1)),
        }
    }

    /// The pairs of cells across an edge, in order along it: `(this side, other side)`.
    pub fn pairs(&self, edge: Edge) -> impl Iterator<Item = (Cell, Cell)> {
        let (a, _) = self.sides(edge);
        let r = self.rect(a);
        let (east, along) = match edge {
            Edge::East { .. } => (true, r.min.y..=r.max.y),
            Edge::South { .. } => (false, r.min.x..=r.max.x),
        };
        along.map(move |i| {
            if east {
                (
                    Cell { x: r.max.x, y: i },
                    Cell {
                        x: r.max.x + 1,
                        y: i,
                    },
                )
            } else {
                (
                    Cell { x: i, y: r.max.y },
                    Cell {
                        x: i,
                        y: r.max.y + 1,
                    },
                )
            }
        })
    }

    /// The edges round a chunk (two to four).
    pub fn edges_of(&self, chunk: ChunkId) -> impl Iterator<Item = Edge> {
        let (col, row, cols, rows) = (
            chunk.0 % self.cols,
            chunk.0 / self.cols,
            self.cols,
            self.rows,
        );
        [
            (col + 1 < cols).then_some(Edge::East { col, row }),
            (col > 0).then(|| Edge::East { col: col - 1, row }),
            (row + 1 < rows).then_some(Edge::South { col, row }),
            (row > 0).then(|| Edge::South { col, row: row - 1 }),
        ]
        .into_iter()
        .flatten()
    }

    /// The chunks with a cell within one of `area`: those whose fields read a cell of it.
    pub fn near(&self, area: CellRect) -> impl Iterator<Item = ChunkId> + '_ {
        let (x0, y0) = (area.min.x.saturating_sub(1), area.min.y.saturating_sub(1));
        let x1 = (area.max.x + 1).min(self.width - 1);
        let y1 = (area.max.y + 1).min(self.height - 1);
        let (c0, c1) = (x0 / self.size_x, x1 / self.size_x);
        (y0 / self.size_y..=y1 / self.size_y)
            .flat_map(move |row| (c0..=c1).map(move |col| self.at(col, row)))
    }

    /// The edges with a cell in `area`.
    pub fn edges_in(&self, area: CellRect) -> impl Iterator<Item = Edge> + '_ {
        let mut out = Vec::new();
        for chunk in self.near(area) {
            let (col, row) = (chunk.0 % self.cols, chunk.0 / self.cols);
            for edge in [Edge::East { col, row }, Edge::South { col, row }] {
                let inside = match edge {
                    Edge::East { .. } => col + 1 < self.cols,
                    Edge::South { .. } => row + 1 < self.rows,
                };
                if inside
                    && self
                        .pairs(edge)
                        .any(|(a, b)| touches(area, a) || touches(area, b))
                {
                    out.push(edge);
                }
            }
        }
        out.into_iter()
    }
}

fn touches(area: CellRect, c: Cell) -> bool {
    c.x >= area.min.x && c.x <= area.max.x && c.y >= area.min.y && c.y <= area.max.y
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x0: u32, y0: u32, x1: u32, y1: u32) -> CellRect {
        CellRect {
            min: Cell { x: x0, y: y0 },
            max: Cell { x: x1, y: y1 },
        }
    }

    #[test]
    fn a_small_map_is_one_chunk() {
        let c = Chunks::new(320, 200);
        assert_eq!(c.count(), 1);
        assert_eq!(c.rect(ChunkId(0)), rect(0, 0, 319, 199));
        assert_eq!(c.edges().count(), 0);
    }

    #[test]
    fn a_large_map_is_cut_into_squares_short_at_the_edge() {
        let c = Chunks::new(1536, 830);
        assert_eq!(c.count(), 96 * 52);
        assert_eq!(c.of(Cell { x: 33, y: 64 }), ChunkId(4 * 96 + 2));
        assert_eq!(c.rect(ChunkId(51 * 96 + 95)), rect(1520, 816, 1535, 829));
        assert_eq!(c.edges().count(), c.edge_count());
        for (i, e) in c.edges().enumerate() {
            assert_eq!(c.edge_index(e), i);
        }
    }

    #[test]
    fn edges_pair_the_cells_across_them() {
        let c = Chunks::sized(10, 7, 4, 4);
        let e = Edge::East { col: 1, row: 1 };
        assert_eq!(c.sides(e), (ChunkId(4), ChunkId(5)));
        let pairs: Vec<_> = c.pairs(e).collect();
        assert_eq!(pairs.len(), 3);
        assert_eq!(pairs[0], (Cell { x: 7, y: 4 }, Cell { x: 8, y: 4 }));
        let s: Vec<_> = c.pairs(Edge::South { col: 2, row: 0 }).collect();
        assert_eq!(
            s,
            [
                (Cell { x: 8, y: 3 }, Cell { x: 8, y: 4 }),
                (Cell { x: 9, y: 3 }, Cell { x: 9, y: 4 })
            ]
        );
    }

    #[test]
    fn a_change_reaches_the_chunks_next_to_it_and_their_edges() {
        let c = Chunks::sized(12, 12, 4, 4);
        // One cell at the west edge of chunk 1 (cells 4–7): chunk 0 reads it too.
        let near: Vec<_> = c.near(rect(4, 1, 4, 1)).collect();
        assert_eq!(near, [ChunkId(0), ChunkId(1)]);
        let edges: Vec<_> = c.edges_in(rect(4, 1, 4, 1)).collect();
        assert_eq!(edges, [Edge::East { col: 0, row: 0 }]);
    }
}
