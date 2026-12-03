//! `Grid<T>`: a generic 2D grid over the battlefield. Terrain, line of sight, fog,
//! flow fields and the spatial hash all build on it. Row-major, origin at (0, 0).

use serde::{Deserialize, Serialize};

use crate::core::math::{Bounds, Scalar, Vec2};

/// A cell coordinate (column, row).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Cell {
    pub x: u32,
    pub y: u32,
}

/// An inclusive rectangle of cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellRect {
    pub min: Cell,
    pub max: Cell,
}

#[derive(Clone, Debug)]
pub struct Grid<T> {
    width: u32,
    height: u32,
    cell_size: Scalar,
    cells: Vec<T>,
}

impl<T: Clone> Grid<T> {
    /// A grid with `width × height` cells, each `cell_size` meters wide, all set to `fill`.
    pub fn new(width: u32, height: u32, cell_size: Scalar, fill: T) -> Grid<T> {
        assert!(width > 0 && height > 0, "grid must have at least one cell");
        assert!(cell_size > 0.0, "cell size must be positive");
        Grid {
            width,
            height,
            cell_size,
            cells: vec![fill; width as usize * height as usize],
        }
    }

    /// A grid from its cells, row by row. Panics unless there are `width × height` of them.
    pub fn from_cells(width: u32, height: u32, cell_size: Scalar, cells: Vec<T>) -> Grid<T> {
        assert!(width > 0 && height > 0, "grid must have at least one cell");
        assert!(cell_size > 0.0, "cell size must be positive");
        assert_eq!(
            cells.len(),
            width as usize * height as usize,
            "cell count must be width × height"
        );
        Grid {
            width,
            height,
            cell_size,
            cells,
        }
    }

    /// The smallest grid of `cell_size` cells that covers `bounds`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn covering(bounds: Bounds, cell_size: Scalar, fill: T) -> Grid<T> {
        let w = (bounds.width / cell_size).ceil().max(1.0) as u32;
        let h = (bounds.height / cell_size).ceil().max(1.0) as u32;
        Grid::new(w, h, cell_size, fill)
    }

    /// Sets every cell to `value`.
    pub fn fill(&mut self, value: T) {
        self.cells.fill(value);
    }
}

impl<T> Grid<T> {
    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn cell_size(&self) -> Scalar {
        self.cell_size
    }

    pub fn len(&self) -> usize {
        self.cells.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// The row-major index of `cell`. Panics if the cell is outside the grid.
    pub fn index(&self, cell: Cell) -> usize {
        assert!(
            cell.x < self.width && cell.y < self.height,
            "{cell:?} outside grid"
        );
        cell.y as usize * self.width as usize + cell.x as usize
    }

    pub fn get(&self, cell: Cell) -> &T {
        &self.cells[self.index(cell)]
    }

    pub fn get_mut(&mut self, cell: Cell) -> &mut T {
        let i = self.index(cell);
        &mut self.cells[i]
    }

    /// The cell containing `pos`. Positions outside the grid map to the nearest edge cell.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn cell_of(&self, pos: Vec2) -> Cell {
        // `as u32` saturates (negative → 0), identically on every target.
        let x = ((pos.x / self.cell_size) as u32).min(self.width - 1);
        let y = ((pos.y / self.cell_size) as u32).min(self.height - 1);
        Cell { x, y }
    }

    /// The cell containing `pos`, or `None` if `pos` is outside the grid (or not finite).
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn try_cell_of(&self, pos: Vec2) -> Option<Cell> {
        let (x, y) = (pos.x / self.cell_size, pos.y / self.cell_size);
        #[allow(clippy::cast_precision_loss)] // grid sides are far below 2^24
        let inside = x >= 0.0 && y >= 0.0 && x < self.width as Scalar && y < self.height as Scalar;
        inside.then_some(Cell {
            x: x as u32,
            y: y as u32,
        })
    }

    /// The cell `(dx, dy)` away from `cell`, if it's inside the grid.
    pub fn offset(&self, cell: Cell, dx: i32, dy: i32) -> Option<Cell> {
        let x = cell.x.checked_add_signed(dx)?;
        let y = cell.y.checked_add_signed(dy)?;
        (x < self.width && y < self.height).then_some(Cell { x, y })
    }

    /// All cells that a circle at `center` with `radius` can touch, clamped to the grid.
    pub fn cells_around(&self, center: Vec2, radius: Scalar) -> CellRect {
        let r = Vec2 {
            x: radius,
            y: radius,
        };
        CellRect {
            min: self.cell_of(center - r),
            max: self.cell_of(center + r),
        }
    }

    /// The cell at row-major `index` (the inverse of `index`).
    #[allow(clippy::cast_possible_truncation)] // grids have far fewer than u32::MAX cells
    pub fn cell_at(&self, index: usize) -> Cell {
        let w = self.width as usize;
        Cell {
            x: (index % w) as u32,
            y: (index / w) as u32,
        }
    }

    /// The four edge-adjacent cells of `cell` that lie inside the grid (west, east, north, south).
    pub fn neighbours4(&self, cell: Cell) -> impl Iterator<Item = Cell> + use<T> {
        let (w, h) = (self.width, self.height);
        let west = (cell.x > 0).then(|| Cell {
            x: cell.x - 1,
            ..cell
        });
        let east = (cell.x + 1 < w).then(|| Cell {
            x: cell.x + 1,
            ..cell
        });
        let north = (cell.y > 0).then(|| Cell {
            y: cell.y - 1,
            ..cell
        });
        let south = (cell.y + 1 < h).then(|| Cell {
            y: cell.y + 1,
            ..cell
        });
        [west, east, north, south].into_iter().flatten()
    }

    /// The bounds this grid covers, in meters.
    #[allow(clippy::cast_precision_loss)] // map sizes are at most a few thousand cells
    pub fn bounds(&self) -> Bounds {
        Bounds {
            width: self.width as Scalar * self.cell_size,
            height: self.height as Scalar * self.cell_size,
        }
    }

    /// All cells, row by row.
    pub fn as_slice(&self) -> &[T] {
        &self.cells
    }

    pub fn as_mut_slice(&mut self) -> &mut [T] {
        &mut self.cells
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::math::vec2;

    #[test]
    fn covering_rounds_up() {
        let g = Grid::covering(
            Bounds {
                width: 10.0,
                height: 4.1,
            },
            2.0,
            0u8,
        );
        assert_eq!((g.width(), g.height()), (5, 3));
        assert_eq!(g.len(), 15);
    }

    #[test]
    fn index_is_row_major() {
        let g = Grid::new(4, 3, 1.0, 0u8);
        assert_eq!(g.index(Cell { x: 0, y: 0 }), 0);
        assert_eq!(g.index(Cell { x: 3, y: 0 }), 3);
        assert_eq!(g.index(Cell { x: 0, y: 1 }), 4);
        assert_eq!(g.index(Cell { x: 3, y: 2 }), 11);
    }

    #[test]
    fn get_and_set() {
        let mut g = Grid::new(3, 3, 1.0, 0u8);
        *g.get_mut(Cell { x: 1, y: 2 }) = 7;
        assert_eq!(*g.get(Cell { x: 1, y: 2 }), 7);
        assert_eq!(g.as_slice().iter().map(|&v| u32::from(v)).sum::<u32>(), 7);
        g.fill(1);
        assert!(g.as_slice().iter().all(|&v| v == 1));
    }

    #[test]
    fn cell_of_clamps_to_the_grid() {
        let g = Grid::new(4, 4, 2.0, ());
        assert_eq!(g.cell_of(vec2(0.0, 0.0)), Cell { x: 0, y: 0 });
        assert_eq!(g.cell_of(vec2(1.99, 2.0)), Cell { x: 0, y: 1 });
        assert_eq!(g.cell_of(vec2(-5.0, 100.0)), Cell { x: 0, y: 3 });
        assert_eq!(g.cell_of(vec2(8.0, 8.0)), Cell { x: 3, y: 3 });
    }

    #[test]
    fn try_cell_of_is_none_outside() {
        let g = Grid::new(4, 4, 2.0, ());
        assert_eq!(g.try_cell_of(vec2(7.99, 0.0)), Some(Cell { x: 3, y: 0 }));
        assert_eq!(g.try_cell_of(vec2(8.0, 0.0)), None);
        assert_eq!(g.try_cell_of(vec2(-0.01, 1.0)), None);
        assert_eq!(g.try_cell_of(vec2(f32::NAN, 1.0)), None);
        assert_eq!(g.offset(Cell { x: 0, y: 3 }, -1, 0), None);
        assert_eq!(
            g.offset(Cell { x: 0, y: 3 }, 1, 0),
            Some(Cell { x: 1, y: 3 })
        );
        assert_eq!(g.offset(Cell { x: 0, y: 3 }, 0, 1), None);
    }

    #[test]
    fn cells_around_covers_the_circle() {
        let g = Grid::new(10, 10, 2.0, ());
        let r = g.cells_around(vec2(5.0, 5.0), 1.5);
        assert_eq!(r.min, Cell { x: 1, y: 1 });
        assert_eq!(r.max, Cell { x: 3, y: 3 });
    }

    #[test]
    fn cell_at_inverts_index() {
        let g = Grid::new(4, 3, 1.0, ());
        for i in 0..g.len() {
            assert_eq!(g.index(g.cell_at(i)), i);
        }
    }

    #[test]
    fn neighbours4_stay_inside() {
        let g = Grid::new(3, 2, 1.0, ());
        let corner: Vec<Cell> = g.neighbours4(Cell { x: 0, y: 0 }).collect();
        assert_eq!(corner, [Cell { x: 1, y: 0 }, Cell { x: 0, y: 1 }]);
        assert_eq!(g.neighbours4(Cell { x: 1, y: 1 }).count(), 3);
    }

    #[test]
    fn bounds_are_size_times_cell_size() {
        let g = Grid::new(5, 3, 2.0, ());
        assert_eq!(
            g.bounds(),
            Bounds {
                width: 10.0,
                height: 6.0
            }
        );
    }

    #[test]
    #[should_panic(expected = "outside grid")]
    fn index_outside_panics() {
        Grid::new(2, 2, 1.0, ()).index(Cell { x: 2, y: 0 });
    }
}
