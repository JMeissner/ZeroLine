//! The validated `air.json` (plan M18): the rules for what flies, the aircraft kinds, and
//! how a weapon reaches the air.

use crate::content::Content;
use crate::content::defs::{Accuracy, AirFireDef, AirframeDef, CrashDef, TargetsDef};
use crate::core::clock::Duration;
use crate::core::ids::{AircraftDefId, WeaponDefId};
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
    pub airframe: AirframeDef,
    pub crash: Option<CrashDef>,
    /// What it fires on patrol, if it's armed: at other aircraft (plan M21) or at the ground
    /// (plan M22), as the weapon targets.
    pub weapon: Option<WeaponDefId>,
    /// How many soldiers it carries (plan M22).
    pub seats: u32,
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
    /// Its slant range while an own air search radar covers it (plan M19), if it has one:
    /// more than `range`.
    pub cued: Option<Scalar>,
}

/// Whether an own air search radar covers a shooter (plan M19): derived where he fires,
/// never stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Radar,
    Alone,
}

impl AirFire {
    pub fn new(d: AirFireDef) -> AirFire {
        AirFire {
            range: d.range,
            ceiling: d.ceiling,
            tracking: d.tracking,
            accuracy: d.accuracy,
            damage: d.damage,
            cued: d.cued.map(|c| c.range),
        }
    }

    /// Its slant range, m: the cued one under an own radar, if it has one.
    pub fn range(&self, cue: Cue) -> Scalar {
        match (cue, self.cued) {
            (Cue::Radar, Some(cued)) => cued.max(self.range),
            _ => self.range,
        }
    }

    /// The slant range to `aircraft` `ground` m away (on the ground), if it reaches it:
    /// no higher than its ceiling and no farther than its range.
    pub fn reach(&self, ground: Scalar, aircraft: &Aircraft, cue: Cue) -> Option<Scalar> {
        self.reach_from(0.0, ground, aircraft, cue)
    }

    /// `reach`, from `height` m up (an aircraft's weapon, plan M21): the slant range over
    /// the altitude between them.
    pub fn reach_from(
        &self,
        height: Scalar,
        ground: Scalar,
        aircraft: &Aircraft,
        cue: Cue,
    ) -> Option<Scalar> {
        if aircraft.altitude > self.ceiling {
            return None;
        }
        let up = aircraft.altitude - height;
        let slant = (ground * ground + up * up).sqrt();
        (slant <= self.range(cue)).then_some(slant)
    }

    /// The chance a shot hits `aircraft` at `slant` m, before the shooter's suppression:
    /// its accuracy at that share of its range × how well it follows the aircraft's speed.
    pub fn chance(&self, slant: Scalar, aircraft: &Aircraft, cue: Cue) -> Scalar {
        let t = (slant / self.range(cue).max(1.0)).clamp(0.0, 1.0);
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
        assert_eq!(flak.reach(0.0, drone, Cue::Alone), Some(500.0));
        let edge = (1500.0f32 * 1500.0 - 500.0 * 500.0).sqrt();
        assert!(flak.reach(edge - 1.0, drone, Cue::Alone).is_some());
        assert!(flak.reach(edge + 1.0, drone, Cue::Alone).is_none());
        let mg = fire(&content, "mg");
        assert!(
            mg.reach(0.0, drone, Cue::Alone).is_none(),
            "above the MG's ceiling"
        );
    }

    #[test]
    fn the_flak_tank_struggles_with_jets_and_the_sam_does_not() {
        let content = shipped_content();
        let (flak, sam) = (fire(&content, "flak_twin"), fire(&content, "sam_short"));
        let (jet, drone) = (kind(&content, "bomber_jet"), kind(&content, "recon_drone"));
        let slant = 1000.0;
        // Against the drone it tracks fully; against the jet half as well.
        let ratio = flak.chance(slant, jet, Cue::Alone) / flak.chance(slant, drone, Cue::Alone);
        assert!((ratio - 0.5).abs() < 1e-3, "{ratio}");
        assert!(sam.chance(slant, jet, Cue::Alone) > 2.0 * flak.chance(slant, jet, Cue::Alone));
        assert!(
            (sam.chance(slant, jet, Cue::Alone) - sam.chance(slant, drone, Cue::Alone)).abs()
                < 1e-6
        );
    }

    #[test]
    fn jets_and_cruise_missiles_fall_only_to_real_aa() {
        let content = shipped_content();
        let (jet, missile) = (
            kind(&content, "attack_jet"),
            kind(&content, "cruise_missile"),
        );
        for gun in ["mg", "hmg", "autocannon", "tank_gun"] {
            let f = fire(&content, gun);
            assert!(f.reach(0.0, jet, Cue::Alone).is_none(), "{gun}");
            assert!(f.reach(0.0, missile, Cue::Alone).is_none(), "{gun}");
        }
        // The slow missile is easy for the Flak tank, the jet much less so.
        let flak = fire(&content, "flak_twin");
        let at = |k| flak.chance(800.0, k, Cue::Alone);
        assert!(
            at(missile) > 1.5 * at(jet),
            "{} vs {}",
            at(missile),
            at(jet)
        );
    }

    #[test]
    fn the_sam_battery_reaches_far_only_under_a_radar() {
        let content = shipped_content();
        let sam = fire(&content, "sam_long");
        let jet = kind(&content, "bomber_jet");
        let cued = sam.cued.expect("a cued range");
        assert!(cued > 3.0 * sam.range, "{cued} vs {}", sam.range);
        let far = 0.8 * cued;
        assert!(sam.reach(far, jet, Cue::Alone).is_none());
        assert!(sam.reach(far, jet, Cue::Radar).is_some());
        // A weapon without a cued range reaches as far either way.
        let flak = fire(&content, "flak_twin");
        assert_eq!(flak.range(Cue::Radar), flak.range(Cue::Alone));
        // Under the radar it's as sure at its old range's edge as it was halfway there.
        let edge = sam.range;
        assert!(sam.chance(edge, jet, Cue::Radar) > sam.chance(edge, jet, Cue::Alone));
    }
}
