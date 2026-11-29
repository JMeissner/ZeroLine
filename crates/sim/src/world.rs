//! `World`: the stores, and nothing else. No logic lives here; systems are free functions
//! that take only the stores they need (see `pipeline.rs`).

use crate::behavior::WanderTuning;
use crate::core::clock::Tick;
use crate::core::rng::Rng;
use crate::core::spatial::SpatialHash;
use crate::forces::Agents;
use crate::map::Map;
use crate::movement::SeparationTuning;
use crate::setup::Setup;

/// The rng stream for the simulation. Fixed, so the seed alone picks the sequence.
const RNG_STREAM: u64 = 0x5a45_524f; // "ZERO"

pub struct World {
    pub clock: Tick,
    pub rng: Rng,
    pub map: Map,
    pub wander: WanderTuning,
    pub separation: SeparationTuning,
    pub agents: Agents,
    /// Derived from `agents`; rebuilt at the end of every tick.
    pub spatial: SpatialHash,
}

impl World {
    /// Empty stores on `map`. Spawning happens in `Sim::new`.
    pub fn new(map: Map, setup: &Setup, seed: u64) -> World {
        let spatial = SpatialHash::new(map.bounds(), setup.spatial_cell_size);
        World {
            clock: Tick::default(),
            rng: Rng::new(seed, RNG_STREAM),
            map,
            wander: setup.wander,
            separation: setup.separation,
            agents: Agents::default(),
            spatial,
        }
    }
}
