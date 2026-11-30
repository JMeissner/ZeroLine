//! `content/territory.json`: how sectors are taken, what supply does, and momentum.

use serde::{Deserialize, Serialize};

use crate::core::math::Scalar;

/// The rules of territory (plan M7, Decisions 1, 5, 6 and 8).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct TerritoryDef {
    pub capture: CaptureDef,
    /// How long the attacker must hold a taken sector before waves arrive there, s.
    pub establish: Scalar,
    pub supply: SupplyDef,
    pub momentum: MomentumDef,
}

/// How a sector changes hands: by standing in it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CaptureDef {
    /// How long taking an empty sector takes, s.
    pub seconds: Scalar,
    /// The fewest soldiers that take a sector.
    pub soldiers: u32,
    /// The taker must have this many times the holder's soldiers in it.
    pub outnumber: Scalar,
    /// Capture progress lost per second while the taker is below `soldiers`.
    pub decay: Scalar,
}

/// Morale recovery of a squad, × these, by the sector its centroid stands in.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct SupplyDef {
    /// In a sector its side holds that's connected to its starting ground.
    pub supplied: Scalar,
    /// In an enemy sector, or in an own sector that's cut off.
    pub cut: Scalar,
}

/// The attacker's momentum, 0–1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct MomentumDef {
    /// Gained when the attacker takes a sector.
    pub taken: Scalar,
    /// Lost when the defender takes one.
    pub retaken: Scalar,
    /// Lost per second.
    pub decay: Scalar,
    /// The wave clock runs × (1 + momentum × this).
    pub wave_speedup: Scalar,
    /// The attacker's ability cooldowns are ÷ (1 + momentum × this), fixed at the cast.
    pub ability_speedup: Scalar,
}
