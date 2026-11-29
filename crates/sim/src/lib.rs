//! ZeroLine simulation core: pure and deterministic. No I/O, no time, no rendering.
//!
//! The public API is `Sim::new`, `step`, `snapshot` and `state_hash`. `step` takes no
//! `Command`s yet (the first arrives in M3), and `snapshot` no viewer (fog arrives in M4).
//! See docs/architecture.md §2.4 and docs/plans/m1-sim-core.md.

pub mod behavior;
pub mod core;
pub mod forces;
pub mod movement;
pub mod output;
mod pipeline;
pub mod setup;
#[cfg(test)]
mod testing;
mod world;

pub use crate::core::clock::Tick;
pub use crate::output::{Snapshot, SnapshotLayout};
pub use crate::setup::{Setup, SetupError};

use crate::world::World;

pub struct Sim {
    world: World,
}

impl Sim {
    pub fn new(setup: &Setup, seed: u64) -> Result<Sim, SetupError> {
        setup.validate()?;
        let mut world = World::new(setup, seed);
        forces::spawn_population(
            &mut world.agents,
            world.bounds,
            setup.population,
            &mut world.rng,
        );
        world.spatial.rebuild(world.agents.positions());
        Ok(Sim { world })
    }

    /// Advance the simulation by one tick (50 ms of game time).
    pub fn step(&mut self) {
        pipeline::step(&mut self.world);
    }

    pub fn tick(&self) -> Tick {
        self.world.clock
    }

    pub fn agent_count(&self) -> usize {
        self.world.agents.len()
    }

    pub fn snapshot(&self) -> Snapshot {
        output::pack(self.world.clock, &self.world.agents)
    }

    /// Hash of the full simulation state, for native-vs-WASM determinism checks.
    pub fn state_hash(&self) -> u64 {
        output::state_hash(&self.world)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::wander_setup;

    fn small_setup() -> Setup {
        let mut setup = wander_setup();
        setup.population.count = 200;
        setup.bounds.width = 60.0;
        setup.bounds.height = 40.0;
        setup
    }

    fn hashes(seed: u64, ticks: usize) -> Vec<u64> {
        let mut sim = Sim::new(&small_setup(), seed).unwrap();
        (0..ticks)
            .map(|_| {
                sim.step();
                sim.state_hash()
            })
            .collect()
    }

    #[test]
    fn step_advances_the_clock() {
        let mut sim = Sim::new(&small_setup(), 1).unwrap();
        sim.step();
        sim.step();
        assert_eq!(sim.tick(), Tick(2));
    }

    #[test]
    fn spawns_the_population() {
        let sim = Sim::new(&small_setup(), 1).unwrap();
        assert_eq!(sim.agent_count(), 200);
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

    #[test]
    fn invalid_setup_is_rejected() {
        let mut setup = small_setup();
        setup.bounds.height = -1.0;
        assert_eq!(
            Sim::new(&setup, 1).err().map(|e| e.field),
            Some("bounds.height")
        );
    }

    #[test]
    fn agents_move_and_stay_in_bounds() {
        let setup = small_setup();
        let mut sim = Sim::new(&setup, 7).unwrap();
        let before = sim.snapshot();
        for _ in 0..400 {
            sim.step();
        }
        assert_ne!(before, sim.snapshot());
        assert!(
            sim.world
                .agents
                .iter()
                .all(|(_, a)| setup.bounds.contains(a.pos))
        );
    }
}
