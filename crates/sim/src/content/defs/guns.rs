//! How a unit's weapon is served and fired, as read: the arc of a mortar's shells
//! (`weapons.json`'s `trajectory`), a gun that's placed and never moves (`units.json`'s
//! `mobility`) and a weapon a crew serves (`units.json`'s `crew`).

use serde::{Deserialize, Serialize};

use crate::core::math::Scalar;

/// How a weapon's rounds fly.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum TrajectoryDef {
    /// Straight at the target: it needs a clear line of fire and hits or misses at once.
    #[default]
    Direct,
    /// Lobbed over whatever is in the way, at anything its side sees from `minRange` m out.
    /// The shell lands `flight` s later where it was aimed, and does nothing but its weapon's
    /// `blast` there.
    Arc {
        #[serde(rename = "minRange")]
        min_range: Scalar,
        flight: Scalar,
    },
}

impl TrajectoryDef {
    pub fn is_direct(&self) -> bool {
        *self == TrajectoryDef::Direct
    }
}

/// Whether a squad can move.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum MobilityDef {
    /// It goes where it's sent.
    #[default]
    Mobile,
    /// Placed in prep facing a way, and it never moves again. It fires only within `arc`°
    /// (the whole traverse) of where it faces, and a shield in front gives it `shield` cover
    /// against weapon fire from there.
    Emplaced { arc: Scalar, shield: Scalar },
}

impl MobilityDef {
    pub fn is_mobile(&self) -> bool {
        *self == MobilityDef::Mobile
    }
}

/// Who in a squad fires its weapon.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum CrewDef {
    /// Every soldier carries one.
    #[default]
    All,
    /// The squad has `guns` of them, each fired by one soldier while the others serve it:
    /// when a gunner falls, the next soldier takes over, and with fewer hands it fires slower.
    Served { guns: u32 },
}

impl CrewDef {
    pub fn is_all(&self) -> bool {
        *self == CrewDef::All
    }
}
