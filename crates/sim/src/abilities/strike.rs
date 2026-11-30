//! A strike: one cast ability in flight, and its target's geometry.

use crate::content::{Ability, TargetDef};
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
    pub cast: Tick,
    /// The next beat of the ability's timeline.
    pub next: u16,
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

    /// Ticks until its first beat at `now` (0 once it has started).
    pub fn until_first(&self, ability: &Ability, now: Tick) -> Duration {
        Duration((self.cast + ability.warning()).0.saturating_sub(now.0))
    }

    /// Ticks until its last beat at `now`.
    pub fn until_end(&self, ability: &Ability, now: Tick) -> Duration {
        Duration((self.cast + ability.lasts()).0.saturating_sub(now.0))
    }

    /// Where the `index`-th of `of` impacts lands.
    ///
    /// - `scatter`: uniform over the target (the disc; a line's corridor). Draws from `rng`.
    /// - `along`: evenly along a line, `from + dir × length × (index + 0.5) / of`.
    /// - `center`: the point, or the line's middle.
    pub fn impact_point(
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
