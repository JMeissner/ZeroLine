//! How an aircraft flies: the shape of its flight, fixed when it's launched (or shot down),
//! and its pose at any tick, a pure function of it. Times in ticks, speeds in m per tick.

use crate::abilities::Strike;
use crate::air::path::{approach_distance, plane_path, pose_along};
use crate::content::{Ability, Action, AirframeDef};
use crate::core::clock::{Duration, TICKS_PER_SECOND, Tick};
use crate::core::math::{Bounds, Scalar, TAU, Vec2, acos, atan2, cos, sin, vec2};
use crate::forces::Side;

/// A drone circles at this share of its reveal's radius, a lap in this many seconds.
pub const ORBIT_SHARE: Scalar = 0.4;
const LAP_SECONDS: Scalar = 9.0;
/// A plane whose strike has one bomb flies its run's line in this long, s.
const LINE_SECONDS: Scalar = 1.5;
/// A plane keeps flying this long after its strike's last impact, s.
const LINGER_SECONDS: Scalar = 4.0;
/// How far past the map's edge an aircraft still flies (and is drawn), m.
pub const MARGIN: Scalar = 40.0;
/// Carriers fly side by side this far apart, m.
const FORMATION: Scalar = 25.0;
/// A downed aircraft is this fast at the start of its fall, as a share of its speed, and
/// slows to half of that by the end.
const FALL_SPEED: Scalar = 0.7;

#[allow(clippy::cast_precision_loss)]
const TPS: Scalar = TICKS_PER_SECOND as Scalar;

/// The shape of an aircraft's flight.
#[derive(Clone, Debug, PartialEq)]
pub enum Flight {
    /// A plane on its run: in from its entry along `path` (eased to reach the run's start
    /// at `at_from`, at `speed`), then straight on along the run. It's done `done` (or once
    /// past the map's edge after its run).
    Run {
        path: Vec<Vec2>,
        launched: Tick,
        at_from: Tick,
        /// m per tick along the run.
        speed: Scalar,
        done: Tick,
    },
    /// A drone (or any carrier on station, plan M21): from `home` to its circle round
    /// `center`, there at `arrive`, round it until `leave`, then straight home at `speed`.
    Orbit {
        home: Vec2,
        center: Vec2,
        radius: Scalar,
        launched: Tick,
        arrive: Tick,
        leave: Tick,
        /// m per tick.
        speed: Scalar,
    },
    /// A loitering munition's dive (plan M21): straight from `from` toward `to` (the
    /// vehicle, followed each tick), from `began`, spent at `lands`.
    Dive {
        from: Vec2,
        to: Vec2,
        began: Tick,
        lands: Tick,
    },
    /// A missile (plan M20): straight from `from` onto `to`, launched at `launched`, there
    /// at `arrive` (its impact's tick), and spent then.
    Missile {
        from: Vec2,
        to: Vec2,
        launched: Tick,
        arrive: Tick,
    },
    /// Shot down at `since` where it was (`from`, heading `heading`): it glides on, slowing,
    /// until it crashes.
    Falling {
        since: Tick,
        from: Vec2,
        heading: Scalar,
        /// m per tick at the start.
        speed: Scalar,
    },
}

/// Where a flight puts its aircraft at a tick: its pose, or that it's done (gone home, off
/// the map, or crashed).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pose {
    At { pos: Vec2, heading: Scalar },
    Done,
}

#[allow(clippy::cast_precision_loss)] // ticks of one battle
fn ticks(t: Tick) -> Scalar {
    t.0 as Scalar
}

impl Flight {
    /// The flight of the `carrier`-th of `count` carriers of `strike` (`ability`), a `kind`,
    /// launched now (its cast).
    pub fn launch(
        strike: &Strike,
        ability: &Ability,
        carrier: u8,
        count: u8,
        kind: &crate::content::Aircraft,
        bounds: Bounds,
    ) -> Flight {
        let speed = kind.speed;
        let start = strike.start(ability);
        let (from, to) = strike.span(ability);
        let home = strike.origin.point_or(off_map(strike.side, from, bounds));
        if kind.airframe == AirframeDef::Missile {
            let first = ability
                .timeline
                .iter()
                .find(|b| matches!(b.action, Action::Impact { .. }))
                .map_or(start, |b| start + b.at);
            return Flight::Missile {
                from: home,
                to: strike.center(ability),
                launched: strike.cast,
                arrive: first,
            };
        }
        if let Some(station) = ability.station() {
            let arrive = start + station.at;
            let radius = station.radius * ORBIT_SHARE;
            return Flight::Orbit {
                home,
                center: strike.center(ability),
                radius,
                launched: strike.cast,
                arrive,
                leave: arrive + station.lasts,
                speed: speed / TPS,
            };
        }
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
        let first = first.unwrap_or(start);
        let line = (to - from).length();
        #[allow(clippy::cast_precision_loss)]
        let (line_ticks, before) = if n <= 1 || last <= first {
            let t = LINE_SECONDS * TPS;
            (t, 0.5 * t)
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

    /// Where it is at `t`, given its map's bounds (an aircraft past the edge after its run
    /// is done).
    pub fn pose(&self, t: Tick, bounds: Bounds, fall: Duration) -> Pose {
        match self {
            Flight::Run {
                path,
                launched,
                at_from,
                speed,
                done,
            } => {
                if t > *done {
                    return Pose::Done;
                }
                let up_to = path.len().saturating_sub(2);
                let approach = super::path::path_length(path, up_to);
                let (pos, heading) = if t < *at_from {
                    let flown = approach_distance(
                        ticks(t) - ticks(*launched),
                        ticks(*at_from) - ticks(*launched),
                        approach,
                        *speed,
                    );
                    pose_along(path, flown, up_to)
                } else {
                    let on = approach + (ticks(t) - ticks(*at_from)) * speed;
                    pose_along(path, on, path.len() - 1)
                };
                if t >= *at_from && !inside(pos, bounds) {
                    return Pose::Done;
                }
                Pose::At { pos, heading }
            }
            Flight::Orbit {
                home,
                center,
                radius,
                launched,
                arrive,
                leave,
                speed,
            } => orbit_pose(
                *home,
                (*center, *radius),
                (*launched, *arrive, *leave),
                *speed,
                t,
            ),
            Flight::Dive {
                from,
                to,
                began,
                lands,
            } => {
                if t >= *lands {
                    return Pose::Done;
                }
                let span = (ticks(*lands) - ticks(*began)).max(1.0);
                let k = ((ticks(t) - ticks(*began)) / span).clamp(0.0, 1.0);
                Pose::At {
                    pos: from.lerp(*to, k),
                    heading: atan2(to.y - from.y, to.x - from.x),
                }
            }
            Flight::Missile {
                from,
                to,
                launched,
                arrive,
            } => {
                if t >= *arrive {
                    return Pose::Done;
                }
                let span = (ticks(*arrive) - ticks(*launched)).max(1.0);
                let k = ((ticks(t) - ticks(*launched)) / span).clamp(0.0, 1.0);
                Pose::At {
                    pos: from.lerp(*to, k),
                    heading: atan2(to.y - from.y, to.x - from.x),
                }
            }
            Flight::Falling {
                since,
                from,
                heading,
                speed,
            } => {
                let span = ticks(Tick(fall.0)).max(1.0);
                let dt = (ticks(t) - ticks(*since)).clamp(0.0, span);
                if t.0 >= since.0 + fall.0 {
                    return Pose::Done;
                }
                let flown = speed * FALL_SPEED * (dt - 0.25 * dt * dt / span);
                Pose::At {
                    pos: *from + Vec2::from_angle(*heading) * flown,
                    heading: *heading,
                }
            }
        }
    }
}

/// A drone's pose at `t`: in from `home`, round its circle, then home.
fn orbit_pose(
    home: Vec2,
    (center, radius): (Vec2, Scalar),
    (launched, arrive, leave): (Tick, Tick, Tick),
    speed: Scalar,
    t: Tick,
) -> Pose {
    let join = join_angle(center, radius, home);
    let at = |angle: Scalar| center + vec2(cos(angle), sin(angle)) * radius;
    let angle_at = |t: Tick| join + TAU * (ticks(t) - ticks(arrive)).max(0.0) / (LAP_SECONDS * TPS);
    if t < arrive {
        let span = ticks(arrive) - ticks(launched);
        let k = if span > 0.0 {
            ((ticks(t) - ticks(launched)) / span).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let joint = at(join);
        return Pose::At {
            pos: home.lerp(joint, k),
            heading: atan2(joint.y - home.y, joint.x - home.x),
        };
    }
    if t < leave {
        let a = angle_at(t);
        return Pose::At {
            pos: at(a),
            heading: a + 0.5 * crate::core::math::PI,
        };
    }
    let from = at(angle_at(leave));
    let way = home - from;
    let flown = (ticks(t) - ticks(leave)) * speed;
    if flown >= way.length() {
        return Pose::Done;
    }
    Pose::At {
        pos: from + way.normalize_or_zero() * flown,
        heading: atan2(way.y, way.x),
    }
}

/// Where on its circle a drone from `home` joins it: where the tangent from home meets it
/// (circling counterclockwise), so it flies straight on into its circle.
fn join_angle(center: Vec2, radius: Scalar, home: Vec2) -> Scalar {
    let d = (home - center).length();
    let alpha = atan2(home.y - center.y, home.x - center.x);
    if d <= radius {
        return alpha;
    }
    alpha + acos(radius / d)
}

/// Whether `p` is on the map or within `MARGIN` of it.
fn inside(p: Vec2, b: Bounds) -> bool {
    p.x >= -MARGIN && p.y >= -MARGIN && p.x <= b.width + MARGIN && p.y <= b.height + MARGIN
}

/// Where an aircraft from overhead comes from: past its side's edge (the defender's left,
/// the attacker's right), level with its target.
fn off_map(side: Side, at: Vec2, b: Bounds) -> Vec2 {
    match side {
        Side::Defender => vec2(-MARGIN, at.y),
        Side::Attacker => vec2(b.width + MARGIN, at.y),
    }
}

impl Flight {
    /// The flight of an aircraft shot down at `now`, where it is.
    pub fn downed(now: Tick, pos: Vec2, heading: Scalar, speed: Scalar) -> Flight {
        Flight::Falling {
            since: now,
            from: pos,
            heading,
            speed: speed / TPS,
        }
    }
}
