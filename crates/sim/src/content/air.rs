//! The validated `air.json` (plan M18): the rules for what flies, the aircraft kinds, and
//! how a weapon reaches the air.

use crate::content::Content;
use crate::content::defs::{Accuracy, AirFireDef, CrashDef, TargetsDef};
use crate::core::clock::Duration;
use crate::core::ids::AircraftDefId;
use crate::core::math::Scalar;

/// The rules for what flies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirRules {
    /// How far from an own squad's middle (on the ground, m) a side sees an enemy aircraft.
    pub sight: Scalar,
    /// How far off its point a bomb of a carrier with no health left lands at most, m.
    pub damaged_scatter: Scalar,
    /// How long a downed aircraft falls before it crashes.
    pub fall: Duration,
}

/// A validated aircraft kind.
#[derive(Clone, Debug, PartialEq)]
pub struct Aircraft {
    pub id: String,
    pub name: String,
    /// m/s.
    pub speed: Scalar,
    /// m.
    pub altitude: Scalar,
    pub health: Scalar,
    pub crash: Option<CrashDef>,
}

/// What a weapon fires at, and how it fires at aircraft.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Targets {
    Ground,
    Air(AirFire),
    /// Aircraft first, the ground when none is in reach.
    Both(AirFire),
}

impl Targets {
    pub fn new(targets: TargetsDef, air: Option<AirFireDef>) -> Targets {
        match (targets, air) {
            (TargetsDef::Air, Some(a)) => Targets::Air(AirFire::new(a)),
            (TargetsDef::Both, Some(a)) => Targets::Both(AirFire::new(a)),
            _ => Targets::Ground,
        }
    }

    /// How it fires at aircraft, if it does.
    pub fn air(&self) -> Option<&AirFire> {
        match self {
            Targets::Ground => None,
            Targets::Air(a) | Targets::Both(a) => Some(a),
        }
    }

    /// Whether it fires at the ground.
    pub fn ground(&self) -> bool {
        !matches!(self, Targets::Air(_))
    }
}

/// How a weapon fires at aircraft.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirFire {
    /// Slant range, m.
    pub range: Scalar,
    pub ceiling: Scalar,
    /// m/s.
    pub tracking: Scalar,
    pub accuracy: Accuracy,
    pub damage: Scalar,
}

impl AirFire {
    pub fn new(d: AirFireDef) -> AirFire {
        AirFire {
            range: d.range,
            ceiling: d.ceiling,
            tracking: d.tracking,
            accuracy: d.accuracy,
            damage: d.damage,
        }
    }

    /// The slant range to `aircraft` `ground` m away (on the ground), if it reaches it:
    /// no higher than its ceiling and no farther than its range.
    pub fn reach(&self, ground: Scalar, aircraft: &Aircraft) -> Option<Scalar> {
        if aircraft.altitude > self.ceiling {
            return None;
        }
        let slant = (ground * ground + aircraft.altitude * aircraft.altitude).sqrt();
        (slant <= self.range).then_some(slant)
    }

    /// The chance a shot hits `aircraft` at `slant` m, before the shooter's suppression:
    /// its accuracy at that range × how well it follows the aircraft's speed.
    pub fn chance(&self, slant: Scalar, aircraft: &Aircraft) -> Scalar {
        let t = (slant / self.range.max(1.0)).clamp(0.0, 1.0);
        let accuracy = self.accuracy.near + (self.accuracy.far - self.accuracy.near) * t;
        let follows = (self.tracking / aircraft.speed.max(1.0)).min(1.0);
        accuracy * follows
    }
}

/// The aircraft an ability flies, validated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Carrier {
    pub aircraft: AircraftDefId,
    /// 1 to 4.
    pub count: u8,
}

impl Carrier {
    /// Which of the carriers carries the `impact`-th impact (counted among the impacts).
    pub fn of_impact(self, impact: u16) -> u8 {
        u8::try_from(impact % u16::from(self.count.max(1))).unwrap_or(0)
    }
}

impl Content {
    pub fn air(&self) -> &AirRules {
        &self.air
    }

    pub fn aircraft(&self, id: AircraftDefId) -> &Aircraft {
        &self.aircraft[id.index()]
    }

    /// Every aircraft kind, in file order.
    pub fn aircraft_kinds(&self) -> impl Iterator<Item = (AircraftDefId, &Aircraft)> {
        (0u16..).map(AircraftDefId).zip(&self.aircraft)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::shipped_content;

    fn fire(content: &Content, weapon: &str) -> AirFire {
        let (_, w) = content.weapons().find(|(_, w)| w.id == weapon).unwrap();
        *w.targets.air().expect("it reaches the air")
    }

    fn kind<'a>(content: &'a Content, id: &str) -> &'a Aircraft {
        content
            .aircraft_kinds()
            .find(|(_, k)| k.id == id)
            .unwrap()
            .1
    }

    #[test]
    fn reach_is_slant_range_under_the_ceiling() {
        let content = shipped_content();
        let flak = fire(&content, "flak_twin");
        let drone = kind(&content, "recon_drone");
        // 500 m up: straight overhead it's 500 m away; 1,500 m is its slant range.
        assert_eq!(flak.reach(0.0, drone), Some(500.0));
        let edge = (1500.0f32 * 1500.0 - 500.0 * 500.0).sqrt();
        assert!(flak.reach(edge - 1.0, drone).is_some());
        assert!(flak.reach(edge + 1.0, drone).is_none());
        let mg = fire(&content, "mg");
        assert!(mg.reach(0.0, drone).is_none(), "above the MG's ceiling");
    }

    #[test]
    fn the_flak_tank_struggles_with_jets_and_the_sam_does_not() {
        let content = shipped_content();
        let (flak, sam) = (fire(&content, "flak_twin"), fire(&content, "sam_short"));
        let (jet, drone) = (kind(&content, "bomber_jet"), kind(&content, "recon_drone"));
        let slant = 1000.0;
        // Against the drone it tracks fully; against the jet half as well.
        let ratio = flak.chance(slant, jet) / flak.chance(slant, drone);
        assert!((ratio - 0.5).abs() < 1e-3, "{ratio}");
        assert!(sam.chance(slant, jet) > 2.0 * flak.chance(slant, jet));
        assert!((sam.chance(slant, jet) - sam.chance(slant, drone)).abs() < 1e-6);
    }
}
