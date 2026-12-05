//! Shapes → cells. A cell belongs to a polygon when its center lies inside, and to a line
//! of some width when its center lies within half that width of the line.
//!
//! Points on an edge follow a half-open rule: an edge counts as crossed only when the
//! cell center lies strictly to its left, with every edge oriented from its lower to its
//! upper end. Two shapes that share an edge compute the exact same expression for it, so a
//! center exactly on that edge belongs to exactly one of them, never to both or neither.

use std::ops::RangeInclusive;

use sim::core::grid::Cell;

use crate::curve::segment_distance;
use crate::source::Point;

/// The four corners of a rectangle.
pub fn rectangle(x: f64, y: f64, width: f64, height: f64) -> [Point; 4] {
    [
        [x, y],
        [x + width, y],
        [x + width, y + height],
        [x, y + height],
    ]
}

/// The cells of a `width × height` map (cells `tile` units wide) whose centers lie inside
/// `polygon`, in row-major order.
///
/// Row by row: each edge crossing a row is crossed by the centers left of some column and
/// by none from there on (the test is monotone along the row), so each edge's column is
/// found with the exact expression of `contains`, and a center is inside where an odd
/// number of edges lie to its right. The same cells as `contains` for every center, in time
/// that grows with the box and the edges, not their product.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
pub fn cells_inside(polygon: &[Point], tile: f64, width: u32, height: u32) -> Vec<Cell> {
    if polygon.len() < 3 {
        return Vec::new();
    }
    let (lo, hi) = bounds(polygon);
    let (xs, ys) = span(lo, hi, tile, width, height);
    let (x0, x1) = (*xs.start(), *xs.end());
    if x0 > x1 {
        return Vec::new();
    }
    let mut cells = Vec::new();
    let mut columns: Vec<i64> = Vec::new();
    for y in ys {
        let py = (y as f64 + 0.5) * tile;
        columns.clear();
        for (i, &a) in polygon.iter().enumerate() {
            let b = polygon[(i + 1) % polygon.len()];
            let (lo, hi) = if a[1] < b[1] { (a, b) } else { (b, a) };
            if py < lo[1] || py >= hi[1] {
                continue;
            }
            let right = |x: i64| crosses_right(lo, hi, [(x as f64 + 0.5) * tile, py]);
            // A guess at the first column the edge isn't right of, then exact.
            let cross = lo[0] + (py - lo[1]) * (hi[0] - lo[0]) / (hi[1] - lo[1]);
            let mut k = ((cross / tile - 0.5).ceil() as i64).clamp(x0, x1 + 1);
            while k > x0 && !right(k - 1) {
                k -= 1;
            }
            while k <= x1 && right(k) {
                k += 1;
            }
            columns.push(k);
        }
        columns.sort_unstable();
        // Edges right of column x: those whose first column past them is beyond x.
        let mut passed = 0;
        for x in x0..=x1 {
            while passed < columns.len() && columns[passed] <= x {
                passed += 1;
            }
            if (columns.len() - passed) % 2 == 1 {
                cells.push(Cell {
                    x: x as u32,
                    y: y as u32,
                });
            }
        }
    }
    cells
}

/// The cells of a `width × height` map whose centers lie within `half_width` of the line
/// through `points`, in row-major order.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
pub fn cells_near(
    points: &[Point],
    half_width: f64,
    tile: f64,
    width: u32,
    height: u32,
) -> Vec<Cell> {
    if points.is_empty() {
        return Vec::new();
    }
    let (lo, hi) = bounds(points);
    let grow = |p: Point, by: f64| [p[0] + by, p[1] + by];
    let (xs, ys) = span(
        grow(lo, -half_width),
        grow(hi, half_width),
        tile,
        width,
        height,
    );
    let mut cells = Vec::new();
    for y in ys {
        for x in xs.clone() {
            let center = [(x as f64 + 0.5) * tile, (y as f64 + 0.5) * tile];
            if near(points, center, half_width) {
                cells.push(Cell {
                    x: x as u32,
                    y: y as u32,
                });
            }
        }
    }
    cells
}

/// Whether `p` lies within `half_width` of the line through `points` (not empty).
pub fn near(points: &[Point], p: Point, half_width: f64) -> bool {
    if points.len() == 1 {
        return segment_distance(p, points[0], points[0]) <= half_width;
    }
    points
        .windows(2)
        .any(|s| segment_distance(p, s[0], s[1]) <= half_width)
}

/// The smallest and largest coordinates of `points` (not empty).
fn bounds(points: &[Point]) -> (Point, Point) {
    let (mut lo, mut hi) = (points[0], points[0]);
    for p in points {
        lo = [lo[0].min(p[0]), lo[1].min(p[1])];
        hi = [hi[0].max(p[0]), hi[1].max(p[1])];
    }
    (lo, hi)
}

/// The columns and rows of cells whose centers can lie between `lo` and `hi`, clamped to
/// the map. Empty when the box lies outside it.
#[allow(clippy::cast_possible_truncation)]
fn span(
    lo: Point,
    hi: Point,
    tile: f64,
    width: u32,
    height: u32,
) -> (RangeInclusive<i64>, RangeInclusive<i64>) {
    let first = |v: f64| (v / tile - 0.5).ceil().max(0.0) as i64;
    let last = |v: f64, n: u32| (v / tile - 0.5).floor().min(f64::from(n) - 1.0) as i64;
    (
        first(lo[0])..=last(hi[0], width),
        first(lo[1])..=last(hi[1], height),
    )
}

/// Even-odd test with the half-open edge rule described above: the rule `cells_inside`
/// follows, one center at a time.
#[cfg(test)]
fn contains(polygon: &[Point], p: Point) -> bool {
    let mut inside = false;
    for (i, &a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        // Orient every edge from its lower to its upper end, so both shapes sharing it
        // evaluate the same expression.
        let (lo, hi) = if a[1] < b[1] { (a, b) } else { (b, a) };
        // Half-open in y; this also skips horizontal edges.
        if p[1] < lo[1] || p[1] >= hi[1] {
            continue;
        }
        if crosses_right(lo, hi, p) {
            inside = !inside;
        }
    }
    inside
}

/// Whether the edge from `lo` up to `hi` crosses the row of `p` to the right of `p`.
fn crosses_right(lo: Point, hi: Point, p: Point) -> bool {
    (lo[0] - p[0]) * (hi[1] - lo[1]) + (p[1] - lo[1]) * (hi[0] - lo[0]) > 0.0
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
        let t = [[0.0, 0.0], [32.0, 0.0], [0.0, 32.0]];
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
        let outside = rectangle(100.0, 100.0, 10.0, 10.0);
        assert_eq!(cells_inside(&outside, TILE, 3, 3), Vec::<Cell>::new());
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
        let upper = [[4.0, 4.0], [44.0, 4.0], [44.0, 44.0]];
        let lower = [[4.0, 4.0], [44.0, 44.0], [4.0, 44.0]];
        let a = cells_inside(&upper, TILE, 6, 6);
        let b = cells_inside(&lower, TILE, 6, 6);
        for i in 0..5 {
            let c = cell(i, i);
            assert!(a.contains(&c) != b.contains(&c), "{c:?}");
        }
    }

    #[test]
    fn rows_give_the_same_cells_as_the_test_of_each_center() {
        // Rings with vertices and edges on cell centers, slivers, a self-crossing ring and
        // one past the map's edge: every cell as `contains` says, center by center.
        let mut rings: Vec<Vec<Point>> = vec![
            vec![[12.0, 4.0], [60.0, 12.0], [36.0, 52.0], [4.0, 44.0]],
            vec![[4.0, 4.0], [76.0, 4.0], [4.0, 76.0], [76.0, 76.0]],
            vec![[-30.0, 20.0], [100.0, 21.0], [-30.0, 22.5]],
            vec![[20.0, 20.0], [20.0, 60.0], [21.0, 60.0], [21.0, 20.0]],
        ];
        // And a few hundred jagged rings from a fixed stream of numbers.
        let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
        let mut next = |range: f64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            // Halves of a cell: on centers, edges and between.
            #[allow(clippy::cast_precision_loss)]
            let v = (seed % 1000) as f64 / 1000.0 * range;
            (v / 4.0).round() * 4.0 - 8.0
        };
        for n in 3..300 {
            rings.push((0..3 + n % 9).map(|_| [next(96.0), next(96.0)]).collect());
        }
        for ring in &rings {
            let fast = cells_inside(ring, TILE, 10, 9);
            let slow: Vec<Cell> = (0..9)
                .flat_map(|y| (0..10).map(move |x| cell(x, y)))
                .filter(|c| {
                    let center = [(f64::from(c.x) + 0.5) * TILE, (f64::from(c.y) + 0.5) * TILE];
                    contains(ring, center)
                })
                .collect();
            assert_eq!(fast, slow, "{ring:?}");
        }
    }

    #[test]
    fn a_line_covers_the_cells_within_half_its_width() {
        // A horizontal line along y = 16, 8 wide: the centers of rows 1 and 2 (y 12 and 20)
        // are exactly 4 away, on its edges, so inside; rows 0 and 3 (y 4 and 28) are 12 away.
        let line = [[0.0, 16.0], [40.0, 16.0]];
        let cells = cells_near(&line, 4.0, TILE, 5, 4);
        let expected: Vec<Cell> = (1..3)
            .flat_map(|y| (0..5).map(move |x| cell(x, y)))
            .collect();
        assert_eq!(cells, expected);
    }

    #[test]
    fn a_diagonal_line_covers_the_cells_along_it() {
        let line = [[0.0, 0.0], [40.0, 40.0]];
        let cells = cells_near(&line, 3.0, TILE, 5, 5);
        assert_eq!(cells, (0..5).map(|i| cell(i, i)).collect::<Vec<_>>());
    }
}
