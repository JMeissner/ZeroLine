//! Polylines: their length, the point at a distance along them, simplification, smoothing,
//! and where text fits along them. Trigonometry goes through `libm`, so the result is the
//! same on every platform.

use crate::curve::segment_distance;
use crate::source::Point;

/// Drawn coordinates are rounded to this many meters.
const STEP: f64 = 0.05;

/// `p` rounded to `STEP`.
pub fn round(p: Point) -> Point {
    let r = |v: f64| (v / STEP).round() * STEP;
    [r(p[0]), r(p[1])]
}

/// The segments of a line, with the closing one for a ring.
fn segments(points: &[Point], closed: bool) -> impl Iterator<Item = (Point, Point)> + '_ {
    let n = points.len();
    let count = match (closed, n) {
        (_, 0 | 1) => 0,
        (true, _) => n,
        (false, _) => n - 1,
    };
    (0..count).map(move |i| (points[i], points[(i + 1) % n]))
}

fn distance(a: Point, b: Point) -> f64 {
    ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt()
}

pub fn length(points: &[Point], closed: bool) -> f64 {
    segments(points, closed).map(|(a, b)| distance(a, b)).sum()
}

/// The point `s` meters along the line (wrapping round a ring, clamped on a line).
pub fn point_at(points: &[Point], closed: bool, s: f64) -> Point {
    let total = length(points, closed);
    let mut s = if closed && total > 0.0 {
        s.rem_euclid(total)
    } else {
        s.clamp(0.0, total)
    };
    for (a, b) in segments(points, closed) {
        let d = distance(a, b);
        if s <= d && d > 0.0 {
            let t = s / d;
            return [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])];
        }
        s -= d;
    }
    if closed {
        points[0]
    } else {
        points[points.len() - 1]
    }
}

/// Douglas-Peucker: drops points that lie within `tolerance` of the line without them.
pub fn simplify(points: &[Point], closed: bool, tolerance: f64) -> Vec<Point> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut line = points.to_vec();
    if closed {
        line.push(points[0]);
    }
    let mut keep = vec![false; line.len()];
    keep[0] = true;
    *keep.last_mut().expect("not empty") = true;
    let mut stack = vec![(0, line.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        let (mut far, mut at) = (0.0, a);
        for i in a + 1..b {
            let d = segment_distance(line[i], line[a], line[b]);
            if d > far {
                (far, at) = (d, i);
            }
        }
        if far > tolerance {
            keep[at] = true;
            stack.push((a, at));
            stack.push((at, b));
        }
    }
    let mut out: Vec<Point> = line
        .iter()
        .zip(&keep)
        .filter(|&(_, &k)| k)
        .map(|(&p, _)| p)
        .collect();
    if closed {
        out.pop();
    }
    out
}

/// Chaikin's corner cutting, `passes` times: each pass replaces every corner by two points a
/// quarter of the way along its segments. A line keeps its ends.
pub fn smooth(points: &[Point], closed: bool, passes: u32) -> Vec<Point> {
    let mut line = points.to_vec();
    for _ in 0..passes {
        if line.len() < 3 {
            break;
        }
        let mut out = Vec::with_capacity(line.len() * 2);
        if !closed {
            out.push(line[0]);
        }
        for (a, b) in segments(&line, closed) {
            out.push([0.75 * a[0] + 0.25 * b[0], 0.75 * a[1] + 0.25 * b[1]]);
            out.push([0.25 * a[0] + 0.75 * b[0], 0.25 * a[1] + 0.75 * b[1]]);
        }
        if !closed {
            out.remove(1);
            out.pop();
            out.push(line[line.len() - 1]);
        }
        line = out;
    }
    line
}

/// A place for text along a line: its middle, and its angle in degrees, turned so the text
/// never reads upside down.
pub type Spot = (Point, f64);

/// Where text `width` meters long fits along a line. The line is cut into parts of about
/// `spacing` meters, one label each; for each part, every spot straight enough to carry the
/// text, the straightest first, so a spot taken by other text can be passed over. Nothing on
/// a line too short for the text.
pub fn label_candidates(
    points: &[Point],
    closed: bool,
    width: f64,
    spacing: f64,
) -> Vec<Vec<Spot>> {
    let total = length(points, closed);
    if points.len() < 2 || total < 1.5 * width || width <= 0.0 {
        return Vec::new();
    }
    let half = width / 2.0;
    // On a line the text must stay between its ends; a ring has none.
    let (from, to) = if closed {
        (0.0, total)
    } else {
        (half, total - half)
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a few parts
    let parts = if spacing.is_finite() {
        ((to - from) / spacing).floor().max(1.0) as u32
    } else {
        1
    };
    let part = (to - from) / f64::from(parts);
    (0..parts)
        .map(|k| {
            let start = from + part * f64::from(k);
            straight_spots(points, closed, start, start + part, half)
        })
        .filter(|spots| !spots.is_empty())
        .collect()
}

/// The middles of the stretches `2 × half` long, centred between `from` and `to` every
/// meter, that bend less than a quarter of the text's height: the straightest first.
fn straight_spots(points: &[Point], closed: bool, from: f64, to: f64, half: f64) -> Vec<Spot> {
    let mut found: Vec<(f64, f64)> = Vec::new(); // (bend, s)
    let mut s = from;
    while s <= to {
        let a = point_at(points, closed, s - half);
        let b = point_at(points, closed, s + half);
        let bend = (1..8)
            .map(|i| {
                let p = point_at(points, closed, s - half + half * f64::from(i) / 4.0);
                segment_distance(p, a, b)
            })
            .fold(0.0, f64::max);
        if bend <= half / 4.0 {
            found.push((bend, s));
        }
        s += 1.0;
    }
    found.sort_by(|x, y| x.0.total_cmp(&y.0));
    found
        .into_iter()
        .map(|(_, s)| {
            let a = point_at(points, closed, s - half);
            let b = point_at(points, closed, s + half);
            let mut angle = libm::atan2(b[1] - a[1], b[0] - a[0]).to_degrees();
            if angle > 90.0 {
                angle -= 180.0;
            } else if angle <= -90.0 {
                angle += 180.0;
            }
            (
                round(point_at(points, closed, s)),
                (angle * 10.0).round() / 10.0,
            )
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::float_cmp)] // exact values by construction
mod tests {
    use super::*;

    const SQUARE: [Point; 4] = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];

    #[test]
    fn lengths_and_points_along_a_line_and_a_ring() {
        assert_eq!(length(&SQUARE, false), 30.0);
        assert_eq!(length(&SQUARE, true), 40.0);
        assert_eq!(point_at(&SQUARE, false, 15.0), [10.0, 5.0]);
        assert_eq!(point_at(&SQUARE, true, 45.0), [5.0, 0.0]);
        assert_eq!(point_at(&SQUARE, false, 99.0), [0.0, 10.0]);
    }

    #[test]
    fn simplify_drops_points_on_a_straight_run() {
        let line = [[0.0, 0.0], [5.0, 0.01], [10.0, 0.0], [10.0, 10.0]];
        assert_eq!(
            simplify(&line, false, 0.1),
            [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]]
        );
        assert_eq!(simplify(&SQUARE, true, 0.1).len(), 4);
    }

    #[test]
    fn smoothing_cuts_corners_and_keeps_a_lines_ends() {
        let line = smooth(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]], false, 1);
        assert_eq!(line, [[0.0, 0.0], [7.5, 0.0], [10.0, 2.5], [10.0, 10.0]]);
        assert_eq!(smooth(&SQUARE, true, 2).len(), 16);
    }

    #[test]
    fn a_label_sits_on_the_straight_part_and_reads_upright() {
        // A long straight run west to east, then a tight zigzag.
        let mut line = vec![[100.0, 50.0], [0.0, 50.0]];
        line.extend((1..10).map(|i| [-f64::from(i) * 2.0, 50.0 + f64::from(i % 2) * 3.0]));
        let parts = label_candidates(&line, false, 20.0, f64::INFINITY);
        assert_eq!(parts.len(), 1);
        let (at, angle) = parts[0][0];
        assert!(
            (10.0..=90.0).contains(&at[0]) && (at[1] - 50.0).abs() < 1e-9,
            "{at:?}"
        );
        assert_eq!(
            angle, 0.0,
            "drawn east to west, it still reads left to right"
        );
    }

    #[test]
    fn a_short_line_has_no_label_and_spacing_gives_more() {
        assert_eq!(
            label_candidates(&[[0.0, 0.0], [10.0, 0.0]], false, 20.0, 50.0),
            Vec::<Vec<Spot>>::new()
        );
        let long = [[0.0, 0.0], [300.0, 0.0]];
        assert_eq!(label_candidates(&long, false, 10.0, 100.0).len(), 2);
    }
}
