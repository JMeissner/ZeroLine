//! Straight lines over the cell grid, in integers only (deterministic everywhere): the cells
//! a line drawn from one cell to another stands on, and its length.

use crate::core::grid::Cell;

/// The cells a line from the centre of `a` to the centre of `b` passes through, in order
/// from `a`. Each shares an edge with the next, so nothing slips through a diagonal line at
/// its corners: where the line passes exactly through a corner, it takes the cell to the
/// side along x first. The cells are the same whichever end the line is drawn from.
pub fn line_cells(a: Cell, b: Cell) -> Vec<Cell> {
    let (start, end) = if a <= b { (a, b) } else { (b, a) };
    let (x0, y0) = (i64::from(start.x), i64::from(start.y));
    let (x1, y1) = (i64::from(end.x), i64::from(end.y));
    let (dx, dy) = ((x1 - x0).abs(), (y1 - y0).abs());
    let (sx, sy) = ((x1 - x0).signum(), (y1 - y0).signum());
    let mut cells = Vec::with_capacity(usize::try_from(dx + dy + 1).unwrap_or(0));
    let (mut x, mut y) = (x0, y0);
    let (mut nx, mut ny) = (0, 0);
    cells.push(start);
    while nx < dx || ny < dy {
        // Which cell edge the line crosses next: the one along x when the crossing at
        // (nx + ½) / dx comes no later than the one at (ny + ½) / dy.
        if (1 + 2 * nx) * dy <= (1 + 2 * ny) * dx {
            x += sx;
            nx += 1;
        } else {
            y += sy;
            ny += 1;
        }
        cells.push(Cell {
            x: u32::try_from(x).expect("between the ends"),
            y: u32::try_from(y).expect("between the ends"),
        });
    }
    if a > b {
        cells.reverse();
    }
    cells
}

/// How long a line from `a` to `b` is, in cells: the distance between their centres, rounded
/// down, plus the cell it starts on. A line along x or y is as long as its cells.
pub fn line_length(a: Cell, b: Cell) -> u32 {
    let dx = u64::from(a.x.abs_diff(b.x));
    let dy = u64::from(a.y.abs_diff(b.y));
    u32::try_from((dx * dx + dy * dy).isqrt() + 1).expect("map sides fit u32")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(x: u32, y: u32) -> Cell {
        Cell { x, y }
    }

    fn edge_connected(cells: &[Cell]) -> bool {
        cells
            .windows(2)
            .all(|w| w[0].x.abs_diff(w[1].x) + w[0].y.abs_diff(w[1].y) == 1)
    }

    #[test]
    fn a_line_along_x_or_y_is_its_row_or_column() {
        assert_eq!(
            line_cells(c(2, 5), c(5, 5)),
            [c(2, 5), c(3, 5), c(4, 5), c(5, 5)]
        );
        assert_eq!(line_cells(c(4, 3), c(4, 1)), [c(4, 3), c(4, 2), c(4, 1)]);
        assert_eq!(line_cells(c(7, 7), c(7, 7)), [c(7, 7)]);
        assert_eq!(line_length(c(2, 5), c(5, 5)), 4);
        assert_eq!(line_length(c(4, 3), c(4, 1)), 3);
        assert_eq!(line_length(c(7, 7), c(7, 7)), 1);
    }

    #[test]
    fn a_slanted_line_leaves_no_gap_at_its_corners() {
        for (a, b) in [
            (c(0, 0), c(5, 5)),
            (c(0, 0), c(7, 3)),
            (c(10, 2), c(3, 9)),
            (c(4, 20), c(9, 1)),
            (c(0, 9), c(1, 0)),
        ] {
            let cells = line_cells(a, b);
            assert_eq!(cells.first(), Some(&a));
            assert_eq!(cells.last(), Some(&b));
            assert!(edge_connected(&cells), "{a:?} → {b:?}: {cells:?}");
            assert_eq!(
                cells.len(),
                (a.x.abs_diff(b.x) + a.y.abs_diff(b.y) + 1) as usize
            );
        }
    }

    #[test]
    fn a_line_stands_on_the_same_cells_from_either_end() {
        for (a, b) in [(c(0, 0), c(4, 4)), (c(3, 1), c(9, 6)), (c(8, 0), c(0, 3))] {
            let mut back = line_cells(b, a);
            back.reverse();
            assert_eq!(line_cells(a, b), back);
        }
    }

    #[test]
    fn a_slanted_line_is_as_long_as_its_ends_are_apart() {
        // 3-4-5: 5 cells apart, plus the first.
        assert_eq!(line_length(c(0, 0), c(3, 4)), 6);
        // √50 ≈ 7.07.
        assert_eq!(line_length(c(0, 0), c(5, 5)), 8);
        assert_eq!(line_length(c(5, 5), c(0, 0)), 8);
    }
}
