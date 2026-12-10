//! `content/behavior.json`: morale, and how squads react to fire.

use serde::{Deserialize, Serialize};

use crate::core::math::Scalar;

/// How squads take cover, break and rally. The same for every unit; units differ by `nerve`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct BehaviorDef {
    pub morale: MoraleDef,
    /// Below this morale a squad falls back to its rally point, still firing.
    pub fall_back: FallBackDef,
    /// Below this morale a squad breaks and runs.
    #[serde(rename = "break")]
    pub breaking: BreakDef,
    pub rout: RoutDef,
    /// A broken or falling-back squad goes back to its order once its morale is this high.
    pub rally: Scalar,
    pub contact: ContactDef,
    pub cover: CoverSearchDef,
    pub out_of_contact: OutOfContactDef,
}

/// What moves a squad's morale (0–1). Losses are divided by the unit's `nerve`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct MoraleDef {
    /// Lost per soldier killed, × 1 / squad size: losing the whole squad costs this much.
    pub casualty: Scalar,
    /// Lost per second at full mean suppression.
    pub suppression: Scalar,
    /// Gained per second while mean suppression is below `calm`.
    pub recovery: Scalar,
    pub calm: Scalar,
    /// Losses of a squad with soldiers in a building are × this.
    pub garrison: Scalar,
    pub cascade: CascadeDef,
    pub support: SupportDef,
}

/// The soldiers around a squad: friends steady it, an enemy that outnumbers its side there
/// shakes it. Both scale all its losses.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct SupportDef {
    /// m, from the squad's centroid to other squads' centroids.
    pub radius: Scalar,
    /// Soldiers of other friendly squads (not shaken) that give full support.
    pub full: Scalar,
    /// Losses × this at full support.
    pub steady: Scalar,
    /// Losses × up to this when the enemy's soldiers (not routed) outnumber the squad's and
    /// its friends': × enemies ÷ friends, at least 1.
    pub outnumbered: Scalar,
}

/// A friendly squad breaking nearby.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CascadeDef {
    /// m, from the broken squad's centroid.
    pub radius: Scalar,
    /// Morale lost, at most once per tick.
    pub shock: Scalar,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct FallBackDef {
    pub below: Scalar,
    /// The shortest fall back, s.
    pub seconds: Scalar,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct BreakDef {
    pub below: Scalar,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct RoutDef {
    /// The shortest rout, s.
    pub seconds: Scalar,
    /// × the unit's speed. A routed soldier ignores suppression and pinning.
    pub speed: Scalar,
}

/// When an advancing squad stops to fight.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct ContactDef {
    /// Mean suppression that counts as contact, even without a target in sight.
    pub suppression: Scalar,
    /// How long contact is remembered after it ends, s.
    pub memory: Scalar,
}

/// How a soldier picks a post when his squad stops.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CoverSearchDef {
    /// Cover a cell must give per meter it is away: score = cover − distance × this.
    pub distance: Scalar,
}

/// How often a soldier far from any enemy steers and picks his stance (he moves every tick,
/// on his last velocity): a large battle's soldiers mostly march or wait out of contact.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct OutOfContactDef {
    /// Every this many ticks, staggered by soldier.
    pub every: u32,
    /// m: out of contact while no enemy squad is within its or the enemy's reach (sight or
    /// weapon range, the longer) plus this.
    pub margin: Scalar,
}
