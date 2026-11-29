//! Polygons and rectangles → cells: a cell belongs to a shape when its center lies inside.
//!
//! Points on an edge follow a half-open rule: an edge counts as crossed only when the
//! cell center lies strictly to its left, with every edge oriented from its lower to its
//! upper end. Two shapes that share an edge compute the exact same expression for it, so a
//! center exactly on that edge belongs to exactly one of them, never to both or neither.

use sim::core::grid::Cell;

/// A point in Tiled's pixel coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Px {
    pub x: f64,
    pub y: f64,
}

/// The four corners of a rectangle.
pub fn rectangle(x: f64, y: f64, width: f64, height: f64) -> [Px; 4] {
    [
        Px { x, y },
        Px { x: x + width, y },
        Px {
            x: x + width,
            y: y + height,
        },
        Px { x, y: y + height },
    ]
}

/// The cells of a `width × height` map (tiles of `tile` px) whose centers lie inside
/// `polygon`, in row-major order.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
pub fn cells_inside(polygon: &[Px], tile: f64, width: u32, height: u32) -> Vec<Cell> {
    if polygon.len() < 3 {
        return Vec::new();
    }
    let (mut lo, mut hi) = (polygon[0], polygon[0]);
    for p in polygon {
        lo = Px {
            x: lo.x.min(p.x),
            y: lo.y.min(p.y),
        };
        hi = Px {
            x: hi.x.max(p.x),
            y: hi.y.max(p.y),
        };
    }
    // Cells whose centers can lie inside the bounding box, clamped to the map.
    let first = |v: f64| ((v / tile - 0.5).ceil().max(0.0)) as u32;
    let last = |v: f64, n: u32| ((v / tile - 0.5).floor().min(f64::from(n) - 1.0)) as i64;
    let (x0, x1) = (first(lo.x), last(hi.x, width));
    let (y0, y1) = (first(lo.y), last(hi.y, height));

    let mut cells = Vec::new();
    for y in i64::from(y0)..=y1 {
        for x in i64::from(x0)..=x1 {
            let center = Px {
                x: (x as f64 + 0.5) * tile,
                y: (y as f64 + 0.5) * tile,
            };
            if contains(polygon, center) {
                cells.push(Cell {
                    x: x as u32,
                    y: y as u32,
                });
            }
        }
    }
    cells
}

/// Even-odd test with the half-open edge rule described above.
fn contains(polygon: &[Px], p: Px) -> bool {
    let mut inside = false;
    for (i, &a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        // Orient every edge from its lower to its upper end, so both shapes sharing it
        // evaluate the same expression.
        let (lo, hi) = if a.y < b.y { (a, b) } else { (b, a) };
        // Half-open in y; this also skips horizontal edges.
        if p.y < lo.y || p.y >= hi.y {
            continue;
        }
        // Where the edge crosses the center's row lies to the right of the center.
        let right = (lo.x - p.x) * (hi.y - lo.y) + (p.y - lo.y) * (hi.x - lo.x) > 0.0;
        if right {
            inside = !inside;
        }
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    const TILE: f64 = 8.0;

    fn cell(x: u32, y: u32) -> Cell {
        Cell { x, y }
    }

    #[test]
    fn a_rectangle_covers_its_cells() {
        let r = rectangle(8.0, 16.0, 24.0, 16.0);
        let cells = cells_inside(&r, TILE, 10, 10);
        let expected: Vec<Cell> = (2..4)
            .flat_map(|y| (1..4).map(move |x| cell(x, y)))
            .collect();
        assert_eq!(cells, expected);
    }

    #[test]
    fn a_triangle() {
        // Right angle at the top-left; the diagonal runs from (32, 0) to (0, 32).
        let t = [
            Px { x: 0.0, y: 0.0 },
            Px { x: 32.0, y: 0.0 },
            Px { x: 0.0, y: 32.0 },
        ];
        let cells = cells_inside(&t, TILE, 10, 10);
        // Center (x + 0.5, y + 0.5) · 8 is inside when x + y + 1 < 4.
        let expected: Vec<Cell> = (0..4)
            .flat_map(|y| (0..4).map(move |x| cell(x, y)))
            .filter(|c| c.x + c.y + 1 < 4)
            .collect();
        assert_eq!(cells, expected);
    }

    #[test]
    fn shapes_are_clamped_to_the_map() {
        let r = rectangle(-16.0, -16.0, 1000.0, 24.0);
        let cells = cells_inside(&r, TILE, 3, 3);
        assert_eq!(cells, [cell(0, 0), cell(1, 0), cell(2, 0)]);
    }

    #[test]
    fn a_center_on_a_shared_edge_belongs_to_exactly_one_shape() {
        // Two rectangles sharing the vertical edge x = 12, which runs through the centers
        // of column 1 (center x = 12), and the horizontal edge y = 20 through row 2.
        let left = rectangle(0.0, 0.0, 12.0, 40.0);
        let right = rectangle(12.0, 0.0, 28.0, 40.0);
        let top = rectangle(0.0, 0.0, 40.0, 20.0);
        let bottom = rectangle(0.0, 20.0, 40.0, 20.0);
        for (a, b) in [(left, right), (top, bottom)] {
            let a = cells_inside(&a, TILE, 5, 5);
            let b = cells_inside(&b, TILE, 5, 5);
            for y in 0..5 {
                for x in 0..5 {
                    let c = cell(x, y);
                    assert!(
                        a.contains(&c) != b.contains(&c),
                        "{c:?} must be in exactly one shape"
                    );
                }
            }
        }
    }

    #[test]
    fn a_center_on_a_shared_diagonal_belongs_to_exactly_one_shape() {
        // A square split along its diagonal, which passes through every diagonal cell's center.
        let upper = [
            Px { x: 4.0, y: 4.0 },
            Px { x: 44.0, y: 4.0 },
            Px { x: 44.0, y: 44.0 },
        ];
        let lower = [
            Px { x: 4.0, y: 4.0 },
            Px { x: 44.0, y: 44.0 },
            Px { x: 4.0, y: 44.0 },
        ];
        let a = cells_inside(&upper, TILE, 6, 6);
        let b = cells_inside(&lower, TILE, 6, 6);
        for i in 0..5 {
            let c = cell(i, i);
            assert!(a.contains(&c) != b.contains(&c), "{c:?}");
        }
    }
}
