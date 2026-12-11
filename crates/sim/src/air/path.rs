//! A plane's way in (plan M18, ported from the client's `bridge/planePath.ts`, which the
//! aiming preview still uses): from its air entry straight to where its turn begins, round a
//! circle onto the run's line, straight along it onto the run's start, and on along the run.
//! The turn is a tangent arc, so the plane never changes heading at a point. Pure geometry, m.

use crate::core::math::{PI, Scalar, TAU, Vec2, acos, atan2, cos, sin, vec2};

/// How tight a plane turns onto its run, m.
pub const TURN_RADIUS: Scalar = 70.0;
/// The turn has a point every this many radians.
const TURN_STEP: Scalar = PI / 36.0;
/// A plane's heading is the way from this far behind it to this far ahead of it, m.
const HEADING_SPAN: Scalar = 4.0;

/// The plane's way: `[entry, …turn…, line-up point, from, to]`. It lines up on the run
/// `line_up` m before the run's start; before that it turns onto the run's line round a
/// circle of `TURN_RADIUS`, which it joins along the tangent from the entry: the circle on
/// the entry's side or, where the entry is inside that one, the circle on the other side.
/// The last two points are always the run's.
#[allow(clippy::many_single_char_names)] // the geometry's names, as in `planePath.ts`
pub fn plane_path(entry: Vec2, from: Vec2, to: Vec2, line_up: Scalar) -> Vec<Vec2> {
    let d = (to - from).length();
    if d < 1e-6 {
        return vec![entry, from];
    }
    let u = (to - from) / d;
    let lined = from - u * line_up;
    let e = entry - lined;
    let a = e.dot(u);
    let left = vec2(-u.y, u.x);
    let across = e.dot(left);
    let r = TURN_RADIUS;
    let b = across.abs();
    let near = a * a + b * b > 2.0 * b * r;
    if (a * a + b * b).sqrt() < 1e-6 {
        return vec![entry, from, to];
    }
    let turn: Scalar = if (across >= 0.0) == near { 1.0 } else { -1.0 };
    let n = left * turn;
    let c = lined + n * r;
    let dist = (entry - c).length();
    let alpha = atan2(entry.y - c.y, entry.x - c.x);
    let beta = acos((r / dist).min(1.0));
    let join = alpha + turn * beta;
    let leave = atan2(lined.y - c.y, lined.x - c.x);
    let sweep = (turn * (leave - join)).rem_euclid(TAU);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // at most 72 steps
    let steps = ((sweep / TURN_STEP).ceil() as u32).max(1);
    let mut out = Vec::with_capacity(steps as usize + 4);
    out.push(entry);
    for i in 0..steps {
        #[allow(clippy::cast_precision_loss)]
        let angle = join + turn * sweep * (i as Scalar) / (steps as Scalar);
        out.push(c + vec2(cos(angle), sin(angle)) * r);
    }
    out.extend([lined, from, to]);
    out
}

/// How long `path`'s first `up_to` segments are, m.
pub fn path_length(path: &[Vec2], up_to: usize) -> Scalar {
    (1..=up_to.min(path.len().saturating_sub(1)))
        .map(|i| (path[i] - path[i - 1]).length())
        .sum()
}

/// The point `distance` m along `path`'s first `up_to` segments: clamped to its start, and
/// past its end on along its last segment's line.
pub fn point_along(path: &[Vec2], distance: Scalar, up_to: usize) -> Vec2 {
    let last = up_to.min(path.len().saturating_sub(1));
    let mut left = distance;
    for i in 1..=last {
        let (a, b) = (path[i - 1], path[i]);
        let length = (b - a).length();
        if left <= length || i == last {
            let t = if length > 0.0 {
                left.max(0.0) / length
            } else {
                0.0
            };
            return a + (b - a) * t;
        }
        left -= length;
    }
    path.first().copied().unwrap_or(Vec2::ZERO)
}

/// Where the plane is `distance` m along `path` (as `point_along`), and its heading: the
/// way from a little behind to a little ahead, so it turns smoothly.
pub fn pose_along(path: &[Vec2], distance: Scalar, up_to: usize) -> (Vec2, Scalar) {
    let at = point_along(path, distance, up_to);
    let back = point_along(path, distance - HEADING_SPAN, up_to);
    let ahead = point_along(path, distance + HEADING_SPAN, up_to);
    (at, atan2(ahead.y - back.y, ahead.x - back.x))
}

/// How far along its way in a plane has come `t` after leaving its entry, to cover `length`
/// in `span` and arrive at `speed`: it slows (or speeds up) evenly, so it reaches its run at
/// the run's speed. One that would have to start backwards starts from still instead. Any
/// units, as long as they agree (ticks and m per tick in the sim, ms and m per ms in the
/// client).
pub fn approach_distance(t: Scalar, span: Scalar, length: Scalar, speed: Scalar) -> Scalar {
    if span <= 0.0 {
        return length;
    }
    let tt = t.clamp(0.0, span);
    let start = (2.0 * length - speed * span) / span;
    if start < 0.0 {
        return length * (tt / span) * (tt / span);
    }
    let accel = (speed * span - length) / (span * span);
    accel * tt * tt + start * tt
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec2, b: Vec2) -> bool {
        (a - b).length() < 1e-3
    }

    // The same cases as the client's `planePath.test.ts`, and a few of its own.
    #[test]
    fn a_plane_from_behind_flies_straight_on() {
        let path = plane_path(vec2(-500.0, 0.0), vec2(0.0, 0.0), vec2(100.0, 0.0), 0.0);
        assert!(close(path[0], vec2(-500.0, 0.0)));
        assert!(close(path[path.len() - 2], vec2(0.0, 0.0)));
        assert!(close(path[path.len() - 1], vec2(100.0, 0.0)));
        let length = path_length(&path, path.len() - 2);
        assert!((length - 500.0).abs() < 1.0, "{length}");
    }

    const FROM: Vec2 = vec2(500.0, 300.0);
    const TO: Vec2 = vec2(600.0, 300.0);

    #[test]
    fn it_starts_at_the_entry_and_ends_lined_up_on_the_run() {
        let path = plane_path(vec2(0.0, 0.0), FROM, TO, 240.0);
        assert!(close(path[0], vec2(0.0, 0.0)));
        let n = path.len();
        assert!(close(path[n - 3], vec2(260.0, 300.0)));
        assert!(close(path[n - 2], FROM) && close(path[n - 1], TO));
    }

    #[test]
    fn it_turns_without_a_corner_on_whichever_side_the_entry_is() {
        for entry in [
            vec2(0.0, 0.0),
            vec2(0.0, 700.0),
            vec2(900.0, 0.0),
            vec2(260.0, 290.0),
        ] {
            let path = plane_path(entry, FROM, TO, 240.0);
            let up_to = path.len() - 2;
            let length = path_length(&path, up_to);
            let (_, mut last) = pose_along(&path, 0.0, up_to);
            let mut d = 2.0;
            while d <= length {
                let (_, heading) = pose_along(&path, d, up_to);
                assert!(crate::core::math::angle_diff(last, heading).abs() < 0.1);
                last = heading;
                d += 2.0;
            }
            assert!(last.abs() < 1e-3, "{entry:?}: {last}");
        }
    }

    #[test]
    fn it_turns_no_tighter_than_it_must() {
        let path = plane_path(vec2(0.0, 0.0), FROM, TO, 240.0);
        let center = vec2(260.0, 300.0 - TURN_RADIUS);
        for p in &path[1..path.len() - 3] {
            assert!(((*p - center).length() - TURN_RADIUS).abs() < 1e-2, "{p:?}");
        }
    }

    #[test]
    fn the_approach_arrives_at_the_run_speed() {
        let (span, length, speed) = (100.0, 900.0, 5.0);
        assert!(approach_distance(0.0, span, length, speed).abs() < 1e-3);
        assert!((approach_distance(span, span, length, speed) - length).abs() < 1e-2);
        let v = approach_distance(span, span, length, speed)
            - approach_distance(span - 1.0, span, length, speed);
        assert!((v - speed).abs() < 0.1, "{v}");
    }

    #[test]
    fn points_past_the_end_go_on_along_the_last_segment() {
        let path = [vec2(0.0, 0.0), vec2(10.0, 0.0), vec2(20.0, 0.0)];
        assert!(close(point_along(&path, 25.0, 2), vec2(25.0, 0.0)));
        assert!(close(point_along(&path, -5.0, 2), vec2(0.0, 0.0)));
        let (at, heading) = pose_along(&path, 15.0, 2);
        assert!(close(at, vec2(15.0, 0.0)));
        assert!(heading.abs() < 1e-4);
    }
}
