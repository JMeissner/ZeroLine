//! A strike: one cast ability in flight, and its target's geometry. Where each impact lands
//! is a pure function of the strike and its beat (plan M11.3d, Decision 8): scatter comes
//! from the strike's own seed, so the snapshot can tell where a shell lands before it does.
//!
//! Its beats count from its **start** (plan M15, Decision 8): the cast, or for a plane
//! flying in from an air entry, the tick it reaches the run's start. Derived, not stored.
//! Those after a loiter (plan M21) count from its dive's end instead: they have no time
//! while it hasn't dived.

use crate::abilities::Origin;
use crate::abilities::largest::{self, Sighting};
use crate::content::{Ability, Action, Beat, ImpactPlace, TargetDef};
use crate::core::clock::{Duration, Tick};
use crate::core::ids::{AbilityDefId, AgentId, SquadId};
use crate::core::math::{Scalar, Vec2, vec2};
use crate::core::rng::Rng;
use crate::forces::Side;

/// What a strike is aimed at: its command's `Target`, with what a lift fixed at the cast.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Aimed {
    Point {
        at: Vec2,
    },
    Line {
        from: Vec2,
        toward: Vec2,
    },
    /// Fly `squad` from its pickup, `from`, to `to` (plan M22).
    Lift {
        squad: SquadId,
        from: Vec2,
        to: Vec2,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    pub ability: AbilityDefId,
    pub side: Side,
    pub target: Aimed,
    /// Where it comes from (plan M15, Decision 6).
    pub origin: Origin,
    pub cast: Tick,
    /// The next beat of the ability's timeline.
    pub next: u16,
    /// Drawn once from `World.rng` at the cast; each impact's scatter comes from
    /// `Rng::new(seed, beat)`.
    pub seed: u64,
    /// Whether its loiter has found its vehicle (plan M21).
    pub dive: Dive,
}

/// A loitering strike's dive (plan M21).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dive {
    /// Not dived: still circling, or its ability doesn't loiter.
    Pending,
    /// Diving since `began` on `agent`, seen at `at` then; it lands at `lands`.
    On {
        agent: AgentId,
        at: Vec2,
        began: Tick,
        lands: Tick,
    },
}

/// One impact of a strike: its beat in the ability's timeline, when and where it lands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Impact {
    pub beat: u16,
    pub tick: Tick,
    pub at: Vec2,
}

impl Strike {
    /// Where its target starts and ends: a point's are the same; a line runs from `from`
    /// toward its heading for the ability's length; a lift from its pickup to its spot.
    pub fn span(&self, ability: &Ability) -> (Vec2, Vec2) {
        match (self.target, ability.target) {
            (Aimed::Line { from, toward }, TargetDef::Line { length, .. }) => {
                (from, line_end(from, toward, length))
            }
            (Aimed::Point { at }, _) => (at, at),
            (Aimed::Line { from, .. }, TargetDef::Area { .. } | TargetDef::Lift { .. }) => {
                (from, from)
            }
            (Aimed::Lift { from, to, .. }, _) => (from, to),
        }
    }

    /// The point's center, the line's middle, or the spot a lift flies to.
    pub fn center(&self, ability: &Ability) -> Vec2 {
        if let Aimed::Lift { to, .. } = self.target {
            return to;
        }
        let (from, to) = self.span(ability);
        from.lerp(to, 0.5)
    }

    /// The tick its beats count from: the cast, or, for a plane from an air entry or a
    /// helicopter from its pad, the cast plus its flight to the run's start (rounded up to a
    /// tick).
    pub fn start(&self, ability: &Ability) -> Tick {
        match (ability.flies_in(), self.origin) {
            (Some(speed), Origin::From { at }) => {
                let (from, _) = self.span(ability);
                self.cast + flight(at, from, speed)
            }
            _ => self.cast,
        }
    }

    /// How long a lift's helicopter flies from the pickup to the spot (plan M22); no time for
    /// any other strike.
    fn ride(&self, ability: &Ability) -> Duration {
        match (self.target, ability.flies_in()) {
            (Aimed::Lift { from, to, .. }, Some(speed)) => flight(from, to, speed),
            _ => Duration(0),
        }
    }

    /// Where it flies (plan M15, Decision 8): from its origin to the run's start, along the
    /// run, and on. None from overhead.
    pub fn flight_path(&self, ability: &Ability) -> Option<[Vec2; 3]> {
        let Origin::From { at } = self.origin else {
            return None;
        };
        let (from, to) = self.span(ability);
        Some([at, from, to])
    }

    /// Ticks until its first beat at `now` (0 once it has started).
    pub fn until_first(&self, ability: &Ability, now: Tick) -> Duration {
        Duration(
            (self.start(ability) + ability.warning())
                .0
                .saturating_sub(now.0),
        )
    }

    /// When its `beat`-th beat comes: its start plus the beat's time (and the ride, for one
    /// after a lift's pickup), or for a beat after a loiter its dive's end plus the beat's time
    /// after the loiter's (none before it dives).
    pub fn beat_at(&self, ability: &Ability, beat: usize) -> Option<Tick> {
        let b = ability.timeline.get(beat)?;
        let after = ability
            .loiter()
            .filter(|&l| beat > l)
            .map(|l| &ability.timeline[l]);
        match (after, self.dive) {
            (None, _) => {
                let ride = match ability.pickup() {
                    Some(pickup) if beat > pickup => self.ride(ability),
                    _ => Duration(0),
                };
                Some(self.start(ability) + b.at + ride)
            }
            (Some(l), Dive::On { lands, .. }) => {
                let Action::Loiter { lasts } = l.action else {
                    unreachable!("a loiter beat")
                };
                Some(lands + Duration(b.at.0.saturating_sub((l.at + lasts).0)))
            }
            (Some(_), Dive::Pending) => None,
        }
    }

    /// When its last beat comes, or at the latest would (a loiter that hasn't dived).
    pub fn ends(&self, ability: &Ability) -> Tick {
        let last = ability.timeline.len().saturating_sub(1);
        self.beat_at(ability, last)
            .unwrap_or(self.start(ability) + ability.lasts())
    }

    /// Ticks until its last beat at `now`.
    pub fn until_end(&self, ability: &Ability, now: Tick) -> Duration {
        Duration(self.ends(ability).0.saturating_sub(now.0))
    }

    /// The impacts landing after `from` and up to `to` (both ticks), in timeline order,
    /// where they'd land if they landed now (`seen`: for `largest`).
    pub fn impacts_between<'a>(
        &self,
        ability: &'a Ability,
        from: Tick,
        to: Tick,
        seen: &'a Sighting<'a>,
    ) -> impl Iterator<Item = Impact> + 'a {
        let strike = *self;
        let timeline = &ability.timeline;
        (0..timeline.len()).filter_map(move |i| {
            let b = timeline[i];
            let tick = strike.beat_at(ability, i)?;
            let beat = u16::try_from(i).expect("a timeline of at most 65,535 beats");
            match b.action {
                Action::Impact { .. } if tick > from && tick <= to => Some(Impact {
                    beat,
                    tick,
                    at: strike.impact_point(ability, beat, seen),
                }),
                _ => None,
            }
        })
    }

    /// Where its `beat`-th beat lands if it lands now (the middle, for a beat that isn't an
    /// impact):
    ///
    /// - `scatter`: uniform over the target (the disc; a line's corridor), drawn from
    ///   `Rng::new(seed, beat)`.
    /// - `along`: evenly along a line, `from + dir × length × (index + 0.5) / of`.
    /// - `center`: the point, or the line's middle.
    /// - `largest`: what `seen` shows its side in the zone (`largest::pick`).
    /// - `dive`: the vehicle its loiter dove on, where it is now (where it was seen if it's
    ///   gone; the middle before it dives).
    ///
    /// Then up to its `spread` m off that, uniform over the disc, from the same rng.
    pub fn impact_point(&self, ability: &Ability, beat: u16, seen: &Sighting<'_>) -> Vec2 {
        self.impact_point_off(ability, beat, 0.0, seen)
    }

    /// `impact_point`, dropped by a damaged carrier (plan M18): up to `off` m off it, uniform
    /// over that disc, from draws on the same `Rng::new(seed, beat)` after the point's own (so
    /// with no spread and no `off` it lands exactly where the place says, drawing nothing
    /// more).
    pub fn impact_point_off(
        &self,
        ability: &Ability,
        beat: u16,
        off: Scalar,
        seen: &Sighting<'_>,
    ) -> Vec2 {
        let Some(&Beat {
            action:
                Action::Impact {
                    place,
                    only,
                    spread,
                    index,
                    of,
                    radius,
                    ..
                },
            ..
        }) = ability.timeline.get(usize::from(beat))
        else {
            return self.center(ability);
        };
        let rng = &mut Rng::new(self.seed, u64::from(beat));
        let at = match place {
            ImpactPlace::Largest => largest::pick(
                seen,
                self.side,
                self.span(ability).0,
                ability.reach(),
                only,
                radius,
            ),
            ImpactPlace::Dive => match self.dive {
                Dive::On { agent, at, .. } => seen.forces.agents.get(agent).map_or(at, |a| a.pos),
                Dive::Pending => self.center(ability),
            },
            _ => self.point(ability, place, index, of, rng),
        };
        let at = within(at, spread, rng);
        within(at, off, rng)
    }

    fn point(
        &self,
        ability: &Ability,
        place: ImpactPlace,
        index: u16,
        of: u16,
        rng: &mut Rng,
    ) -> Vec2 {
        let (from, to) = self.span(ability);
        match (place, ability.target) {
            (ImpactPlace::Center | ImpactPlace::Largest | ImpactPlace::Dive, _) => {
                from.lerp(to, 0.5)
            }
            (ImpactPlace::Along, _) => {
                let t = (Scalar::from(index) + 0.5) / Scalar::from(of.max(1));
                from.lerp(to, t)
            }
            (ImpactPlace::Scatter, TargetDef::Area { radius } | TargetDef::Lift { radius }) => {
                let r = radius * rng.next_f32().sqrt();
                let a = rng.angle();
                from + Vec2::from_angle(a) * r
            }
            (ImpactPlace::Scatter, TargetDef::Line { width, .. }) => {
                let along = rng.next_f32();
                let across = (rng.next_f32() - 0.5) * width;
                let dir = (to - from).normalize_or_zero();
                from.lerp(to, along) + vec2(-dir.y, dir.x) * across
            }
        }
    }
}

/// How long a flight from `a` to `b` takes at `speed` m/s, rounded up to a tick.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a flight of minutes
#[allow(clippy::cast_precision_loss)] // 20 ticks a second
fn flight(a: Vec2, b: Vec2, speed: Scalar) -> Duration {
    let seconds = (b - a).length() / speed.max(1.0);
    let ticks = (seconds * crate::core::clock::TICKS_PER_SECOND as Scalar).ceil();
    Duration(ticks.max(0.0) as u32)
}

/// `at`, or up to `r` m off it, uniform over that disc (drawing nothing for none).
fn within(at: Vec2, r: Scalar, rng: &mut Rng) -> Vec2 {
    if r <= 0.0 {
        return at;
    }
    let d = r * rng.next_f32().sqrt();
    at + Vec2::from_angle(rng.angle()) * d
}

/// The end of a line from `from` toward `toward`, `length` m long.
pub fn line_end(from: Vec2, toward: Vec2, length: Scalar) -> Vec2 {
    from + (toward - from).normalize_or_zero() * length
}
