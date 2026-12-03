//! Paths → straight segments. A smooth path is a centripetal Catmull-Rom curve through its
//! points (what you click is where the line goes), broken at its corners and flattened until
//! no piece strays more than `TOLERANCE` from the curve.
//!
//! Only basic IEEE operations and `sqrt`, so the result is the same on every platform and
//! in WASM: the editor flattens with this same code.

use crate::source::{Path, Point};

/// How far a flattened curve may stray from the true one, in meters.
pub const TOLERANCE: f64 = 0.25;

/// Subdivisions of one curve segment are at most 2^this.
const MAX_DEPTH: u32 = 10;
/// Every curve segment is split at least 2^this times, so an S-bend whose middle lies on its
/// chord is still followed.
const MIN_DEPTH: u32 = 2;

/// The path as a polyline. `closed` makes it a ring: the last point joins the first, and the
/// first point isn't repeated at the end.
pub fn flatten(path: Path<'_>, closed: bool) -> Vec<Point> {
    let points = path.points;
    if !path.smooth || points.len() < 3 {
        return points.to_vec();
    }
    let corner = |i: usize| path.corners.contains(&i);
    let n = points.len();
    if closed && !(0..n).any(corner) {
        return ring(points);
    }

    // The point sequence to follow, starting at a corner when closed, then split at every
    // corner into open pieces.
    let order: Vec<usize> = if closed {
        let first = (0..n).find(|&i| corner(i)).expect("checked above");
        (0..=n).map(|k| (first + k) % n).collect()
    } else {
        (0..n).collect()
    };
    let mut out: Vec<Point> = vec![points[order[0]]];
    let mut start = 0;
    for k in 1..order.len() {
        let last = k == order.len() - 1;
        if last || corner(order[k]) {
            let piece: Vec<Point> = order[start..=k].iter().map(|&i| points[i]).collect();
            out.extend(open_curve(&piece).into_iter().skip(1));
            start = k;
        }
    }
    if closed {
        out.pop(); // back at the first point
    }
    out
}

/// An open curve through `points` (at least two), with straight-on ends.
fn open_curve(points: &[Point]) -> Vec<Point> {
    let n = points.len();
    if n == 2 {
        return points.to_vec();
    }
    let mut out = vec![points[0]];
    for i in 0..n - 1 {
        let p1 = points[i];
        let p2 = points[i + 1];
        let p0 = if i == 0 {
            mirror(p2, p1)
        } else {
            points[i - 1]
        };
        let p3 = if i + 2 < n {
            points[i + 2]
        } else {
            mirror(p1, p2)
        };
        segment([p0, p1, p2, p3], &mut out);
    }
    out
}

/// A closed curve through every point.
fn ring(points: &[Point]) -> Vec<Point> {
    let n = points.len();
    let mut out = vec![points[0]];
    for i in 0..n {
        let at = |k: usize| points[(i + k + n - 1) % n];
        segment([at(0), at(1), at(2), at(3)], &mut out);
    }
    out.pop(); // back at the first point
    out
}

/// `a` reflected through `b`: a phantom point that makes the curve leave `b` heading
/// straight away from `a`.
fn mirror(a: Point, b: Point) -> Point {
    [2.0 * b[0] - a[0], 2.0 * b[1] - a[1]]
}

/// Appends the curve from `p[1]` to `p[2]` (not `p[1]` itself, which is already there).
#[allow(clippy::float_cmp)] // only an exact repeat has no length
fn segment(p: [Point; 4], out: &mut Vec<Point>) {
    if p[1] == p[2] {
        return;
    }
    let curve = Segment::new(p);
    subdivide(&curve, (0.0, p[1]), (1.0, p[2]), 0, out);
}

fn subdivide(
    curve: &Segment,
    (u0, a): (f64, Point),
    (u1, b): (f64, Point),
    depth: u32,
    out: &mut Vec<Point>,
) {
    let mid = f64::midpoint(u0, u1);
    let m = curve.at(mid);
    let split = depth < MIN_DEPTH || (depth < MAX_DEPTH && off_chord(m, a, b) > TOLERANCE);
    if split {
        subdivide(curve, (u0, a), (mid, m), depth + 1, out);
        subdivide(curve, (mid, m), (u1, b), depth + 1, out);
    } else {
        out.push(b);
    }
}

/// One centripetal Catmull-Rom segment, evaluated by Barry and Goldman's pyramid.
struct Segment {
    p: [Point; 4],
    t: [f64; 4],
}

impl Segment {
    fn new(p: [Point; 4]) -> Segment {
        // Knot spacing is the square root of the distance; coincident points get a tiny
        // spacing instead of zero, so nothing divides by zero.
        let step = |a: Point, b: Point| {
            let d2 = (b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2);
            d2.sqrt().sqrt().max(1e-6)
        };
        let t1 = step(p[0], p[1]);
        let t2 = t1 + step(p[1], p[2]);
        let t3 = t2 + step(p[2], p[3]);
        Segment {
            p,
            t: [0.0, t1, t2, t3],
        }
    }

    /// The point at `u` ∈ [0, 1] between `p[1]` and `p[2]`.
    fn at(&self, u: f64) -> Point {
        let [t0, t1, t2, t3] = self.t;
        let [p0, p1, p2, p3] = self.p;
        let t = t1 + u * (t2 - t1);
        let lerp = |a: Point, b: Point, ta: f64, tb: f64| {
            let (wa, wb) = ((tb - t) / (tb - ta), (t - ta) / (tb - ta));
            [wa * a[0] + wb * b[0], wa * a[1] + wb * b[1]]
        };
        let a1 = lerp(p0, p1, t0, t1);
        let a2 = lerp(p1, p2, t1, t2);
        let a3 = lerp(p2, p3, t2, t3);
        let b1 = lerp(a1, a2, t0, t2);
        let b2 = lerp(a2, a3, t1, t3);
        lerp(b1, b2, t1, t2)
    }
}

/// The distance from `p` to the segment `a`–`b`.
pub fn segment_distance(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx * dx + dy * dy;
    let t = if length == 0.0 {
        0.0
    } else {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length).clamp(0.0, 1.0)
    };
    let (cx, cy) = (a[0] + t * dx, a[1] + t * dy);
    ((p[0] - cx).powi(2) + (p[1] - cy).powi(2)).sqrt()
}

fn off_chord(m: Point, a: Point, b: Point) -> f64 {
    segment_distance(m, a, b)
}

#[cfg(test)]
#[allow(clippy::float_cmp)] // the curve passes exactly through its points
mod tests {
    use super::*;

    fn path<'a>(points: &'a [Point], smooth: bool, corners: &'a [usize]) -> Path<'a> {
        Path {
            points,
            smooth,
            corners,
        }
    }

    fn contains(line: &[Point], p: Point) -> bool {
        line.iter().any(|q| q == &p)
    }

    /// The largest distance from any flattened point to the circle of `r` around the origin.
    fn off_circle(line: &[Point], r: f64) -> f64 {
        line.iter()
            .map(|p| ((p[0].powi(2) + p[1].powi(2)).sqrt() - r).abs())
            .fold(0.0, f64::max)
    }

    fn circle(n: usize, r: f64) -> Vec<Point> {
        (0..n)
            .map(|i| {
                #[allow(clippy::cast_precision_loss)]
                let a = std::f64::consts::TAU * i as f64 / n as f64;
                [r * a.cos(), r * a.sin()]
            })
            .collect()
    }

    #[test]
    fn a_straight_path_is_its_points() {
        let points = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]];
        assert_eq!(flatten(path(&points, false, &[]), false), points);
        assert_eq!(flatten(path(&points, false, &[]), true), points);
    }

    #[test]
    fn a_smooth_line_goes_through_every_point_and_ends_at_its_ends() {
        let points = [[0.0, 0.0], [20.0, 10.0], [40.0, 0.0], [60.0, 10.0]];
        let line = flatten(path(&points, true, &[]), false);
        // Each of the three curve segments is split at least 2^MIN_DEPTH times.
        assert!(line.len() > 3 * 4, "{}", line.len());
        for p in points {
            assert!(contains(&line, p), "{p:?}");
        }
        assert_eq!(line.first(), Some(&points[0]));
        assert_eq!(line.last(), Some(&points[3]));
    }

    #[test]
    fn a_smooth_ring_follows_a_circle_within_the_tolerance() {
        let points = circle(8, 50.0);
        let ring = flatten(path(&points, true, &[]), true);
        assert_ne!(
            ring.first(),
            ring.last(),
            "the ring doesn't repeat its start"
        );
        // Catmull-Rom through 8 points of a circle bulges a little; the flattening adds at
        // most TOLERANCE on top.
        assert!(off_circle(&ring, 50.0) < 1.0, "{}", off_circle(&ring, 50.0));
        // Consecutive flattened points are close to the curve: no long chords.
        for w in ring.windows(2) {
            let mid = [
                f64::midpoint(w[0][0], w[1][0]),
                f64::midpoint(w[0][1], w[1][1]),
            ];
            assert!(off_circle(&[mid], 50.0) < 1.0 + TOLERANCE);
        }
    }

    #[test]
    fn a_corner_stays_sharp() {
        // A square with one sharp corner: the curve passes through the corner, and the
        // points right before and after it lie on the straight-ish runs into it.
        let points = [[0.0, 0.0], [40.0, 0.0], [40.0, 40.0], [0.0, 40.0]];
        let ring = flatten(path(&points, true, &[2]), true);
        let at = ring.iter().position(|p| p == &[40.0, 40.0]).unwrap();
        let before = ring[(at + ring.len() - 1) % ring.len()];
        let after = ring[(at + 1) % ring.len()];
        let into = [40.0 - before[0], 40.0 - before[1]];
        let out = [after[0] - 40.0, after[1] - 40.0];
        let cos = (into[0] * out[0] + into[1] * out[1])
            / ((into[0].powi(2) + into[1].powi(2)).sqrt()
                * (out[0].powi(2) + out[1].powi(2)).sqrt());
        assert!(cos < 0.5, "the turn at the corner is sharp (cos {cos})");
        for p in points {
            assert!(contains(&ring, p), "{p:?}");
        }
    }

    #[test]
    fn an_open_line_breaks_at_its_corners() {
        let points = [[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [40.0, 20.0]];
        let line = flatten(path(&points, true, &[1, 2]), false);
        // Every piece between corners is two points: a straight segment.
        assert_eq!(line, points);
    }

    #[test]
    fn repeated_points_give_finite_coordinates() {
        let points = [
            [0.0, 0.0],
            [0.0, 0.0],
            [10.0, 5.0],
            [10.0, 5.0],
            [20.0, 0.0],
        ];
        for closed in [false, true] {
            let line = flatten(path(&points, true, &[]), closed);
            assert!(line.iter().all(|p| p[0].is_finite() && p[1].is_finite()));
        }
    }

    #[test]
    fn flattening_is_deterministic() {
        let points = circle(7, 33.0);
        let a = flatten(path(&points, true, &[3]), true);
        let b = flatten(path(&points, true, &[3]), true);
        assert_eq!(a, b);
    }

    #[test]
    fn distance_to_a_segment() {
        assert!((segment_distance([5.0, 3.0], [0.0, 0.0], [10.0, 0.0]) - 3.0).abs() < 1e-12);
        assert!((segment_distance([13.0, 4.0], [0.0, 0.0], [10.0, 0.0]) - 5.0).abs() < 1e-12);
        assert!((segment_distance([3.0, 4.0], [0.0, 0.0], [0.0, 0.0]) - 5.0).abs() < 1e-12);
    }
}
