//! The validated territory rules (`territory.json`), with times in ticks and rates per tick.

use crate::content::defs::TerritoryDef;
use crate::core::clock::{Duration, TICK_SECONDS};
use crate::core::math::Scalar;

#[derive(Clone, Debug, PartialEq)]
pub struct TerritoryRules {
    /// Capture progress gained per tick while taking a sector.
    pub capture_rate: Scalar,
    /// The fewest soldiers that take a sector.
    pub capture_soldiers: u32,
    /// The taker must have this many times the holder's soldiers.
    pub outnumber: Scalar,
    /// Capture progress lost per tick while the taker is too few.
    pub capture_decay: Scalar,
    /// How long a taken sector must be held before waves arrive there.
    pub establish: Duration,
    /// Morale recovery × this in a supplied own sector.
    pub supplied: Scalar,
    /// Morale recovery × this in an enemy sector or a cut-off own one.
    pub cut: Scalar,
    pub momentum_taken: Scalar,
    pub momentum_retaken: Scalar,
    /// Momentum lost per tick.
    pub momentum_decay: Scalar,
    pub wave_speedup: Scalar,
    pub ability_speedup: Scalar,
}

impl TerritoryRules {
    pub fn new(def: &TerritoryDef) -> TerritoryRules {
        TerritoryRules {
            capture_rate: TICK_SECONDS / def.capture.seconds,
            capture_soldiers: def.capture.soldiers,
            outnumber: def.capture.outnumber,
            capture_decay: def.capture.decay * TICK_SECONDS,
            establish: Duration::from_seconds(def.establish),
            supplied: def.supply.supplied,
            cut: def.supply.cut,
            momentum_taken: def.momentum.taken,
            momentum_retaken: def.momentum.retaken,
            momentum_decay: def.momentum.decay * TICK_SECONDS,
            wave_speedup: def.momentum.wave_speedup,
            ability_speedup: def.momentum.ability_speedup,
        }
    }
}
