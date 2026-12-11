//! A strike: one cast ability in flight, and its target's geometry. Where each impact lands
//! is a pure function of the strike and its beat (plan M11.3d, Decision 8): scatter comes
//! from the strike's own seed, so the snapshot can tell where a shell lands before it does.
//!
//! Its beats count from its **start** (plan M15, Decision 8): the cast, or for a plane
//! flying in from an air entry, the tick it reaches the run's start. Derived, not stored.

use crate::abilities::Origin;
use crate::content::{Ability, Action, ApproachDef, TargetDef};
use crate::core::clock::{Duration, Tick};
use crate::core::ids::AbilityDefId;
use crate::core::math::{Scalar, Vec2, vec2};
use crate::core::rng::Rng;
use crate::forces::Side;
use crate::orders::Target;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    pub ability: AbilityDefId,
    pub side: Side,
    pub target: Target,
    /// Where it comes from (plan M15, Decision 6).
    pub origin: Origin,
    pub cast: Tick,
    /// The next beat of the ability's timeline.
    pub next: u16,
    /// Drawn once from `World.rng` at the cast; each impact's scatter comes from
    /// `Rng::new(seed, beat)`.
    pub seed: u64,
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
    /// toward its heading for the ability's length.
    pub fn span(&self, ability: &Ability) -> (Vec2, Vec2) {
        match (self.target, ability.target) {
            (Target::Line { from, toward }, TargetDef::Line { length, .. }) => {
                (from, line_end(from, toward, length))
            }
            (Target::Point { at }, _) => (at, at),
            (Target::Line { from, .. }, TargetDef::Area { .. }) => (from, from),
        }
    }

    /// The point's center, or the line's middle.
    pub fn center(&self, ability: &Ability) -> Vec2 {
        let (from, to) = self.span(ability);
        from.lerp(to, 0.5)
    }

    /// The tick its beats count from: the cast, or, for a plane from an air entry, the cast
    /// plus its flight from the entry to the run's start (rounded up to a tick).
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a flight of minutes
    #[allow(clippy::cast_precision_loss)] // 20 ticks a second
    pub fn start(&self, ability: &Ability) -> Tick {
        match (ability.approach, self.origin) {
            (ApproachDef::AirEntry { speed }, Origin::From { at }) => {
                let (from, _) = self.span(ability);
                let seconds = (from - at).length() / speed.max(1.0);
                let ticks = (seconds * crate::core::clock::TICKS_PER_SECOND as Scalar).ceil();
                self.cast + Duration(ticks.max(0.0) as u32)
            }
            _ => self.cast,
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

    /// Ticks until its last beat at `now`.
    pub fn until_end(&self, ability: &Ability, now: Tick) -> Duration {
        Duration(
            (self.start(ability) + ability.lasts())
                .0
                .saturating_sub(now.0),
        )
    }

    /// The impacts landing after `from` and up to `to` (both ticks), in timeline order.
    pub fn impacts_between<'a>(
        &self,
        ability: &'a Ability,
        from: Tick,
        to: Tick,
    ) -> impl Iterator<Item = Impact> + 'a {
        let strike = *self;
        let start = self.start(ability);
        let timeline = &ability.timeline;
        (0..timeline.len()).filter_map(move |i| {
            let b = timeline[i];
            let tick = start + b.at;
            let beat = u16::try_from(i).expect("a timeline of at most 65,535 beats");
            match b.action {
                Action::Impact {
                    place, index, of, ..
                } if tick > from && tick <= to => Some(Impact {
                    beat,
                    tick,
                    at: strike.impact_point(ability, place, index, of, beat),
                }),
                _ => None,
            }
        })
    }

    /// Where the `index`-th of `of` impacts lands, the strike's `beat`-th beat.
    ///
    /// - `scatter`: uniform over the target (the disc; a line's corridor), drawn from
    ///   `Rng::new(seed, beat)`.
    /// - `along`: evenly along a line, `from + dir × length × (index + 0.5) / of`.
    /// - `center`: the point, or the line's middle.
    pub fn impact_point(
        &self,
        ability: &Ability,
        place: crate::content::ImpactPlace,
        index: u16,
        of: u16,
        beat: u16,
    ) -> Vec2 {
        self.impact_point_off(ability, place, index, of, beat, 0.0)
    }

    /// `impact_point`, dropped by a damaged carrier (plan M18): up to `spread` m off it,
    /// uniform over that disc, from draws on the same `Rng::new(seed, beat)` after the
    /// point's own (so with no spread it lands exactly where `impact_point` says).
    pub fn impact_point_off(
        &self,
        ability: &Ability,
        place: crate::content::ImpactPlace,
        index: u16,
        of: u16,
        beat: u16,
        spread: Scalar,
    ) -> Vec2 {
        let rng = &mut Rng::new(self.seed, u64::from(beat));
        let at = self.point(ability, place, index, of, rng);
        if spread <= 0.0 {
            return at;
        }
        let r = spread * rng.next_f32().sqrt();
        at + Vec2::from_angle(rng.angle()) * r
    }

    fn point(
        &self,
        ability: &Ability,
        place: crate::content::ImpactPlace,
        index: u16,
        of: u16,
        rng: &mut Rng,
    ) -> Vec2 {
        use crate::content::ImpactPlace;
        let (from, to) = self.span(ability);
        match (place, ability.target) {
            (ImpactPlace::Center, _) => from.lerp(to, 0.5),
            (ImpactPlace::Along, _) => {
                let t = (Scalar::from(index) + 0.5) / Scalar::from(of.max(1));
                from.lerp(to, t)
            }
            (ImpactPlace::Scatter, TargetDef::Area { radius }) => {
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

/// The end of a line from `from` toward `toward`, `length` m long.
pub fn line_end(from: Vec2, toward: Vec2, length: Scalar) -> Vec2 {
    from + (toward - from).normalize_or_zero() * length
}
