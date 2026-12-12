//! How an aircraft flies: the shape of its flight, fixed when it's launched (or shot down),
//! and its pose at any tick, a pure function of it. Times in ticks, speeds in m per tick.

use crate::abilities::Strike;
use crate::air::run;
use crate::air::stops::{self, Hover, Stop};
use crate::content::{Ability, Action, AirframeDef};
use crate::core::clock::{Duration, TICKS_PER_SECOND, Tick};
use crate::core::math::{Bounds, Scalar, TAU, Vec2, acos, atan2, cos, sin, vec2};
use crate::forces::Side;

/// A drone circles at this share of its reveal's radius, a lap in this many seconds.
pub const ORBIT_SHARE: Scalar = 0.4;
const LAP_SECONDS: Scalar = 9.0;
/// A plane whose strike has one bomb flies its run's line in this long, s.
pub(super) const LINE_SECONDS: Scalar = 1.5;
/// How far past the map's edge an aircraft still flies (and is drawn), m.
pub const MARGIN: Scalar = 40.0;
/// A downed aircraft is this fast at the start of its fall, as a share of its speed, and
/// slows to half of that by the end.
const FALL_SPEED: Scalar = 0.7;

#[allow(clippy::cast_precision_loss)]
pub(super) const TPS: Scalar = TICKS_PER_SECOND as Scalar;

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
    /// A helicopter (plan M22): from `home` to each of its `stops` in turn, then home at
    /// `speed`.
    Stops {
        home: Vec2,
        stops: Vec<Stop>,
        launched: Tick,
        /// m per tick.
        speed: Scalar,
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
pub(super) fn ticks(t: Tick) -> Scalar {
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
        let (from, _) = strike.span(ability);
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
        if kind.airframe == AirframeDef::Helicopter {
            return Flight::Stops {
                home,
                stops: stops::stops(strike, ability, home),
                launched: strike.cast,
                speed: speed / TPS,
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
        run::launch(strike, ability, home, carrier, count, speed)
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
                run::pose(path, (*launched, *at_from), *speed, t, bounds)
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
            Flight::Stops {
                home,
                stops,
                launched,
                speed,
            } => stops::pose(*home, stops, *launched, *speed, t),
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
pub(super) fn inside(p: Vec2, b: Bounds) -> bool {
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
    /// A helicopter's flight home from `pos`, where it is now; any other flight as it was.
    #[must_use]
    pub fn recalled(self, now: Tick, pos: Vec2) -> Flight {
        match self {
            Flight::Stops { home, speed, .. } => Flight::Stops {
                home,
                stops: vec![Stop {
                    at: pos,
                    arrive: now,
                    leave: now,
                    hover: Hover::Down,
                }],
                launched: now,
                speed,
            },
            other => other,
        }
    }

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
