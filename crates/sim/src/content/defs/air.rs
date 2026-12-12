//! `content/air.json`: the rules for what flies, and every kind of aircraft (plan M18).
//! A weapon reaches the air through its `targets` and `air` block (`weapons.json`), an
//! ability flies its aircraft through its `carrier` (`abilities.json`).

use serde::{Deserialize, Serialize};

use crate::content::defs::Accuracy;
use crate::core::math::Scalar;

/// `air.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AirDef {
    /// How far from an own squad (on the ground, m) a side sees an enemy aircraft.
    pub sight: Scalar,
    /// How far off its point a bomb of a carrier with no health left would land, m: less
    /// for one less damaged, none for one unhurt.
    pub damaged_scatter: Scalar,
    /// How long a downed aircraft falls before it crashes, s.
    pub fall: Scalar,
    pub aircraft: Vec<AircraftDef>,
}

/// One kind of aircraft. How it looks is the client's (by its id).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AircraftDef {
    pub id: String,
    pub name: String,
    /// m/s. AA's `tracking` is measured against it.
    pub speed: Scalar,
    /// How high it flies, m: above an AA weapon's `ceiling` it's out of reach.
    pub altitude: Scalar,
    pub health: Scalar,
    /// How it flies (plan M20): a plane, or a missile spent on its impact.
    #[serde(default, skip_serializing_if = "AirframeDef::is_plane")]
    #[cfg_attr(feature = "ts", tsify(optional))]
    pub airframe: AirframeDef,
    /// What it does to the ground where it crashes; a drone or a missile just breaks up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crash: Option<CrashDef>,
    /// What it fires on patrol: a weapon id (`weapons.json`). One that targets the air fires
    /// at other aircraft (plan M21), its `air` block used as AA's, over the altitude between
    /// them; one that targets the ground fires at what its side sees there (plan M22).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", tsify(optional))]
    pub weapon: Option<String>,
    /// How many soldiers it carries (plan M22): a lifted squad must fit.
    #[serde(default, skip_serializing_if = "no_seats")]
    #[cfg_attr(feature = "ts", tsify(optional))]
    pub seats: u32,
}

/// How an aircraft flies (plan M20).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum AirframeDef {
    /// Flies its strike's run (or its drone's circle) and leaves.
    #[default]
    Plane,
    /// Flies straight from its entry onto the strike's middle and is spent there: gone at its
    /// impact, with no crash.
    Missile,
    /// Flies from its pad to each place it's needed, hovers or lands there, and goes home
    /// (plan M22).
    Helicopter,
}

impl AirframeDef {
    pub fn is_plane(&self) -> bool {
        *self == AirframeDef::Plane
    }
}

/// A crash's blast.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CrashDef {
    pub radius: Scalar,
    pub damage: Scalar,
    pub suppression: Scalar,
}

/// What a weapon fires at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum TargetsDef {
    /// Only the ground (every weapon before M18).
    #[default]
    Ground,
    /// Only aircraft (a missile launcher).
    Air,
    /// Aircraft first, the ground when none is in reach (an AA gun).
    Both,
}

impl TargetsDef {
    pub fn is_ground(&self) -> bool {
        *self == TargetsDef::Ground
    }
}

/// How a weapon fires at aircraft.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AirFireDef {
    /// The farthest it reaches, m, as slant range: √(ground distance² + altitude²).
    pub range: Scalar,
    /// The highest it reaches, m.
    pub ceiling: Scalar,
    /// How fast a target it follows, m/s: against a faster one its accuracy falls by
    /// `tracking ÷ speed`.
    pub tracking: Scalar,
    /// Hit chance at no distance and at full range, before tracking.
    pub accuracy: Accuracy,
    /// Damage of one hit.
    pub damage: Scalar,
    /// Its reach while an own air search radar covers it (plan M19); without one, `range`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", tsify(optional))]
    pub cued: Option<CuedDef>,
}

/// How far a weapon reaches the air while an own radar covers it (plan M19).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CuedDef {
    /// Slant range, m: more than the weapon's own `range`.
    pub range: Scalar,
}

/// A structure's air search radar (plan M19): its side tracks the enemy aircraft within
/// `range`, and its AA within `range` fires to its cued reach.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct RadarDef {
    /// m, on the ground, from the structure's middle.
    pub range: Scalar,
}

/// The aircraft an ability flies.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CarrierDef {
    /// An aircraft `id` (`air.json`).
    pub aircraft: String,
    /// How many fly together; impact *i* is carried by aircraft *i* mod `count`.
    #[serde(default = "one")]
    pub count: u32,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if takes a reference
fn no_seats(n: &u32) -> bool {
    *n == 0
}

fn one() -> u32 {
    1
}
