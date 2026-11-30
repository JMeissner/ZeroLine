//! `content/doctrines.json`: how the enemy commander plays (plan M8, Decision 13).

use serde::{Deserialize, Serialize};

use crate::core::math::Scalar;

/// One doctrine's tuning. The slice has one doctrine, *Steamroller*, so these are its
/// fields; a second doctrine turns this into an enum tagged by `kind`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct DoctrineDef {
    pub id: String,
    pub name: String,
    /// How often the commander decides, s.
    pub period: Scalar,
    pub staging: StagingDef,
    /// The share of a push's squads that must stand in the staging zone before it launches.
    pub launch: Scalar,
    /// The share of the squads in the zone held back when the push launches.
    pub reserve: Scalar,
    pub commit: CommitDef,
    /// The push is spent when its fighting soldiers drop below this share of those launched.
    pub spent: Scalar,
    pub attack: AttackDef,
    /// How long a sighting of the enemy is remembered, s.
    pub memory: Scalar,
    /// Scores closer than this are a tie, which the rng breaks.
    pub tie: Scalar,
    pub weights: WeightsDef,
}

/// The gathering before a push.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct StagingDef {
    /// The push launches no sooner than this after the report, s.
    pub min: Scalar,
    /// …and at the latest this long after it, s.
    pub max: Scalar,
    /// The staging zone's side, m.
    pub size: Scalar,
}

/// When the reserve goes in.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CommitDef {
    /// The target's capture progress at which the reserve is committed, 0–1.
    pub capture: Scalar,
}

/// How long a push may run.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AttackDef {
    /// A push that hasn't taken its target after this long is spent, s.
    pub max: Scalar,
}

/// The weight of each term of a sector's score (`ai::scoring`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct WeightsDef {
    pub weakness: Scalar,
    pub depth: Scalar,
    pub reach: Scalar,
    pub persistence: Scalar,
}
