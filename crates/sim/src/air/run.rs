//! A plane's run (plan M18): in from its entry, turning onto the line its strike is aimed
//! along, over each place as its bomb is due there, and on off the map.

use crate::abilities::Strike;
use crate::air::flight::{Flight, LINE_SECONDS, Pose, TPS, inside, ticks};
use crate::air::path::{approach_distance, path_length, plane_path, pose_along};
use crate::content::{Ability, Action};
use crate::core::clock::{Duration, Tick};
use crate::core::math::{Bounds, Scalar, Vec2, vec2};

/// A plane keeps flying this long after its strike's last impact, s.
const LINGER_SECONDS: Scalar = 4.0;
/// Carriers fly side by side this far apart, m.
const FORMATION: Scalar = 25.0;

/// The run of the `carrier`-th of `count` carriers of `strike` (`ability`) from `home`, at
/// `speed` m/s on its way in.
pub(super) fn launch(
    strike: &Strike,
    ability: &Ability,
    home: Vec2,
    carrier: u8,
    count: u8,
    speed: Scalar,
) -> Flight {
    let start = strike.start(ability);
    let (from, to) = strike.span(ability);
    // This carrier's impacts: when the first and last fall, and how many.
    let mut first = None;
    let mut last = start;
    let mut n = 0u32;
    let mut ordinal = 0u16;
    let mut end = start;
    for b in &ability.timeline {
        if let Action::Impact { .. } = b.action {
            let mine = ability
                .carrier
                .is_none_or(|c| c.of_impact(ordinal) == carrier);
            if mine {
                first.get_or_insert(start + b.at);
                last = start + b.at;
                n += 1;
            }
            ordinal += 1;
            end = start + b.at;
        }
    }
    // Paratroopers jump right over their area (plan M22), where bombs are let go early.
    let drop = ability
        .timeline
        .iter()
        .find(|b| matches!(b.action, Action::Drop { .. }))
        .map(|b| start + b.at);
    if let Some(drop) = drop {
        first.get_or_insert(drop);
        end = end.max(drop);
    }
    let first = first.unwrap_or(start);
    let line = (to - from).length();
    #[allow(clippy::cast_precision_loss)]
    let (line_ticks, before) = if n <= 1 || last <= first {
        let t = LINE_SECONDS * TPS;
        (t, if drop.is_some() { 0.0 } else { 0.5 * t })
    } else {
        let t = n as Scalar * (ticks(last) - ticks(first)) / (n - 1) as Scalar;
        (t, 0.5 * t / n as Scalar)
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a tick, ≥ the cast
    let at_from = Tick((ticks(first) - before).max(ticks(strike.cast)).round() as u32);
    let run_speed = if line > 1e-3 {
        line / line_ticks.max(1.0)
    } else {
        speed / TPS
    };
    // Its run: along the line, or for a point target straight over it from the entry.
    let (from, to) = if line > 1e-3 {
        (from, to)
    } else {
        let dir = (from - home).normalize_or_zero();
        let dir = if dir == Vec2::ZERO {
            vec2(1.0, 0.0)
        } else {
            dir
        };
        (from, from + dir * 100.0)
    };
    // It lines up on its run as far out as it flies in the strike's warning (the
    // approach's speed is the carrier's: `content::load` checks it).
    let line_up = speed * ability.warning().seconds();
    let mut path = plane_path(home, from, to, line_up);
    let dir = (to - from).normalize_or_zero();
    let side_step = vec2(-dir.y, dir.x)
        * ((Scalar::from(carrier) - 0.5 * Scalar::from(count.max(1) - 1)) * FORMATION);
    for p in &mut path {
        *p += side_step;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let done = end + Duration((LINGER_SECONDS * TPS) as u32);
    Flight::Run {
        path,
        launched: strike.cast,
        at_from,
        speed: run_speed,
        done,
    }
}

/// Where a plane is at `t` that flies `path`, `launched` then and at its run's start at
/// `at_from`, at `speed` m per tick from there; done once it's past the map's edge after that.
pub(super) fn pose(
    path: &[Vec2],
    (launched, at_from): (Tick, Tick),
    speed: Scalar,
    t: Tick,
    bounds: Bounds,
) -> Pose {
    let up_to = path.len().saturating_sub(2);
    let approach = path_length(path, up_to);
    let (pos, heading) = if t < at_from {
        let flown = approach_distance(
            ticks(t) - ticks(launched),
            ticks(at_from) - ticks(launched),
            approach,
            speed,
        );
        pose_along(path, flown, up_to)
    } else {
        let on = approach + (ticks(t) - ticks(at_from)) * speed;
        pose_along(path, on, path.len() - 1)
    };
    if t >= at_from && !inside(pos, bounds) {
        return Pose::Done;
    }
    Pose::At { pos, heading }
}
