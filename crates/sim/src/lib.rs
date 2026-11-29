//! ZeroLine simulation core.
//!
//! M0 skeleton: the state is only a seed and a clock. M1 widens the API to
//! `Sim::new(content, map, setup, seed)` and `step(&[Command]) -> TickOutput`
//! (see docs/architecture.md §2.4).

pub mod core;

use crate::core::clock::Tick;
use crate::core::hash::Fnv1a;

pub struct Sim {
    seed: u64,
    clock: Tick,
}

impl Sim {
    pub fn new(seed: u64) -> Sim {
        Sim {
            seed,
            clock: Tick::default(),
        }
    }

    /// Advance the simulation by one tick.
    pub fn step(&mut self) {
        self.clock = self.clock.next();
    }

    pub fn tick(&self) -> Tick {
        self.clock
    }

    /// Hash of the full simulation state, for native-vs-WASM determinism checks.
    pub fn state_hash(&self) -> u64 {
        Fnv1a::default().u64(self.seed).u32(self.clock.0).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hashes(seed: u64, ticks: usize) -> Vec<u64> {
        let mut sim = Sim::new(seed);
        (0..ticks)
            .map(|_| {
                sim.step();
                sim.state_hash()
            })
            .collect()
    }

    #[test]
    fn step_advances_the_clock() {
        let mut sim = Sim::new(1);
        sim.step();
        sim.step();
        assert_eq!(sim.tick(), Tick(2));
    }

    #[test]
    fn hash_changes_every_tick() {
        let h = hashes(42, 100);
        assert!(h.windows(2).all(|w| w[0] != w[1]));
    }

    #[test]
    fn same_seed_gives_same_hash_sequence() {
        assert_eq!(hashes(42, 100), hashes(42, 100));
    }

    #[test]
    fn different_seeds_give_different_hashes() {
        assert_ne!(hashes(42, 10), hashes(43, 10));
    }
}
