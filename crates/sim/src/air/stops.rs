//! How a helicopter flies (plan M22): from its pad to each place it's needed, there on time,
//! and home. Its stops come from its strike's beats, so they can't disagree with them. Pure,
//! as every flight: its pose at any tick.

use crate::abilities::{Aimed, Strike};
use crate::air::flight::Pose;
use crate::content::{Ability, Action};
use crate::core::clock::{TICKS_PER_SECOND, Tick};
use crate::core::math::{Scalar, TAU, Vec2, atan2, cos, sin, vec2};

/// A gunship hovers this share of its area's radius out from the middle, on the side it came
/// from.
pub const STANDOFF: Scalar = 0.6;
/// It sways this far to either side (rad, round the middle), there and back in this long, s.
const SWAY: Scalar = 0.5;
const SWAY_SECONDS: Scalar = 16.0;
/// On its way home a helicopter takes this long to get to its speed, s.
const SPOOL_SECONDS: Scalar = 2.0;

#[allow(clippy::cast_precision_loss)]
const TPS: Scalar = TICKS_PER_SECOND as Scalar;

/// One place a helicopter stays at: there at `arrive`, off again at `leave`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    pub at: Vec2,
    pub arrive: Tick,
    pub leave: Tick,
    pub hover: Hover,
}

/// How it stays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hover {
    /// On the ground, still.
    Down,
    /// In the air, swaying from side to side round `round`, its nose on it.
    Facing { round: Vec2 },
}

/// The stops of `strike`'s helicopter from `home`: a lift's pickup and spot, each reached as
/// long before its beat as the beat waits; or a patrol's place at the edge of its area.
pub fn stops(strike: &Strike, ability: &Ability, home: Vec2) -> Vec<Stop> {
    match strike.target {
        Aimed::Lift { from, to, .. } => lift(strike, ability, from, to),
        Aimed::Point { .. } | Aimed::Line { .. } => patrol(strike, ability, home),
    }
}

fn lift(strike: &Strike, ability: &Ability, from: Vec2, to: Vec2) -> Vec<Stop> {
    let mut out = Vec::with_capacity(2);
    for (i, beat) in ability.timeline.iter().enumerate() {
        let (at, waits) = match beat.action {
            Action::Pickup { waits } => (from, waits),
            Action::SetDown { waits } => (to, waits),
            _ => continue,
        };
        let Some(leave) = strike.beat_at(ability, i) else {
            continue;
        };
        out.push(Stop {
            at,
            arrive: Tick(leave.0.saturating_sub(waits.0)),
            leave,
            hover: Hover::Down,
        });
    }
    out
}

fn patrol(strike: &Strike, ability: &Ability, home: Vec2) -> Vec<Stop> {
    let Some(station) = ability.station() else {
        return Vec::new();
    };
    let center = strike.center(ability);
    let out = (home - center).normalize_or_zero();
    let out = if out == Vec2::ZERO {
        vec2(1.0, 0.0)
    } else {
        out
    };
    let arrive = strike.start(ability) + station.at;
    vec![Stop {
        at: center + out * (station.radius * STANDOFF),
        arrive,
        leave: arrive + station.lasts,
        hover: Hover::Facing { round: center },
    }]
}

/// Where a helicopter is at `t` that left `home` at `launched`, stays at each of `stops` in
/// turn and flies home at `speed` m per tick; done once it's home.
pub fn pose(home: Vec2, stops: &[Stop], launched: Tick, speed: Scalar, t: Tick) -> Pose {
    let (mut from, mut left) = (home, launched);
    let mut heading = 0.0;
    for stop in stops {
        let way = stop.at - from;
        if way.length_squared() > 1e-6 {
            heading = atan2(way.y, way.x);
        }
        if t < stop.arrive {
            let k = span(left, t) / span(left, stop.arrive).max(1.0);
            let k = k.clamp(0.0, 1.0);
            return Pose::At {
                pos: from.lerp(stop.at, k * k * (3.0 - 2.0 * k)),
                heading,
            };
        }
        let (pos, facing) = stay(stop, heading, t.min(stop.leave));
        if t < stop.leave {
            return Pose::At {
                pos,
                heading: facing,
            };
        }
        (from, left, heading) = (pos, stop.leave, facing);
    }
    let way = home - from;
    let dt = span(left, t);
    let spool = SPOOL_SECONDS * TPS;
    let flown = speed
        * if dt < spool {
            0.5 * dt * dt / spool
        } else {
            dt - 0.5 * spool
        };
    if flown >= way.length() {
        return Pose::Done;
    }
    Pose::At {
        pos: from + way.normalize_or_zero() * flown,
        heading: atan2(way.y, way.x),
    }
}

/// Its place and heading at `stop` at `t`, having come in heading `heading`.
fn stay(stop: &Stop, heading: Scalar, t: Tick) -> (Vec2, Scalar) {
    match stop.hover {
        Hover::Down => (stop.at, heading),
        Hover::Facing { round } => {
            let turn = SWAY * sin(TAU * span(stop.arrive, t) / (SWAY_SECONDS * TPS));
            let arm = stop.at - round;
            let (c, s) = (cos(turn), sin(turn));
            let arm = vec2(arm.x * c - arm.y * s, arm.x * s + arm.y * c);
            (round + arm, atan2(-arm.y, -arm.x))
        }
    }
}

/// The ticks from `a` to `b` (0 if it's earlier).
#[allow(clippy::cast_precision_loss)] // ticks of one battle
fn span(a: Tick, b: Tick) -> Scalar {
    b.since(a).0 as Scalar
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: Vec2 = vec2(0.0, 0.0);

    fn at(stops: &[Stop], t: u32) -> Option<(Vec2, Scalar)> {
        match pose(HOME, stops, Tick(0), 3.0, Tick(t)) {
            Pose::At { pos, heading } => Some((pos, heading)),
            Pose::Done => None,
        }
    }

    fn down(x: Scalar, arrive: u32, leave: u32) -> Stop {
        Stop {
            at: vec2(x, 0.0),
            arrive: Tick(arrive),
            leave: Tick(leave),
            hover: Hover::Down,
        }
    }

    #[test]
    fn it_stays_still_at_each_stop_between_its_ticks_then_goes_home() {
        let stops = [down(300.0, 100, 180), down(600.0, 280, 340)];
        assert_eq!(at(&stops, 0).unwrap().0, HOME);
        for t in [100, 140, 179] {
            assert_eq!(at(&stops, t).unwrap().0, vec2(300.0, 0.0), "{t}");
        }
        assert!(at(&stops, 230).unwrap().0.x > 400.0);
        assert_eq!(at(&stops, 300).unwrap().0, vec2(600.0, 0.0));
        // Home: 600 m at 3 m per tick, and the time to get to its speed.
        assert!(at(&stops, 340 + 200).is_some());
        assert!(at(&stops, 340 + 225).is_none());
    }

    #[test]
    fn it_never_jumps() {
        let round = vec2(300.0, 0.0);
        let hover = Stop {
            at: vec2(230.0, 0.0),
            arrive: Tick(90),
            leave: Tick(690),
            hover: Hover::Facing { round },
        };
        let mut last = HOME;
        let mut home_at = None;
        for t in 0..1000 {
            let Some((pos, heading)) = at(&[hover], t) else {
                home_at = Some(t);
                break;
            };
            assert!((pos - last).length() < 6.0, "{t}: {last:?} to {pos:?}");
            last = pos;
            if (90..690).contains(&t) {
                assert!(((pos - round).length() - 70.0).abs() < 1e-2, "{t}");
                let nose = Vec2::from_angle(heading);
                assert!(nose.dot((round - pos).normalize_or_zero()) > 0.999, "{t}");
            }
        }
        assert!(home_at.is_some_and(|t| t > 700), "{home_at:?}");
    }
}
