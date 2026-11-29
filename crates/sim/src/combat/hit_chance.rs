//! The chance that one shot hits.

use crate::content::{CombatRules, Weapon};
use crate::core::math::Scalar;

/// The best chance any shot gets.
pub const MAX_CHANCE: Scalar = 0.95;

/// `lerp(near, far, distance / range)`, then less for the target's cover (more if it's
/// exposed), the shooter's suppression and moving; clamped to `[0, MAX_CHANCE]`.
pub fn hit_chance(
    weapon: &Weapon,
    distance: Scalar,
    cover: Scalar,
    suppression: Scalar,
    moving: bool,
    rules: &CombatRules,
) -> Scalar {
    let t = (distance / weapon.range).clamp(0.0, 1.0);
    let base = weapon.accuracy.near + (weapon.accuracy.far - weapon.accuracy.near) * t;
    let rattled = 1.0 - rules.suppression.accuracy * suppression;
    let moving = if moving { rules.moving_accuracy } else { 1.0 };
    (base * (1.0 - cover) * rattled * moving).clamp(0.0, MAX_CHANCE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::shipped_content;

    fn chance(distance: Scalar, cover: Scalar, suppression: Scalar, moving: bool) -> Scalar {
        let content = shipped_content();
        let rifle = content.weapons().find(|(_, w)| w.id == "rifle").unwrap().1;
        hit_chance(
            rifle,
            distance,
            cover,
            suppression,
            moving,
            content.combat(),
        )
    }

    #[test]
    fn falls_with_range() {
        assert!((chance(0.0, 0.0, 0.0, false) - 0.45).abs() < 1e-6);
        assert!((chance(120.0, 0.0, 0.0, false) - 0.1).abs() < 1e-6);
        assert!((chance(60.0, 0.0, 0.0, false) - 0.275).abs() < 1e-6);
        assert!((chance(500.0, 0.0, 0.0, false) - 0.1).abs() < 1e-6);
    }

    #[test]
    fn cover_suppression_and_moving_change_it() {
        let open = chance(50.0, 0.0, 0.0, false);
        assert!(chance(50.0, 0.35, 0.0, false) < open);
        assert!(chance(50.0, -0.25, 0.0, false) > open);
        assert!(chance(50.0, 0.0, 1.0, false) < open);
        assert!((chance(50.0, 0.0, 0.0, true) - open * 0.5).abs() < 1e-6);
    }

    #[test]
    fn is_clamped() {
        assert!((chance(0.0, -10.0, 0.0, false) - MAX_CHANCE).abs() < 1e-6);
        assert!(chance(0.0, 2.0, 0.0, false).abs() < 1e-6);
    }
}
