//! ZeroLine simulation core: pure and deterministic. No I/O, no time, no rendering.
//!
//! The public API is `Sim::new`, `step`, `snapshot` and `state_hash`. `step` takes no
//! `Command`s yet (the first arrives in M3), and `snapshot` no viewer (fog arrives in M4).
//! See docs/architecture.md §2.4 and docs/plans/m2-map-terrain.md.

pub mod behavior;
pub mod core;
pub mod forces;
pub mod map;
pub mod movement;
pub mod output;
mod pipeline;
pub mod setup;
#[cfg(test)]
mod testing;
mod world;

pub use crate::core::clock::Tick;
pub use crate::map::MapDef;
pub use crate::output::{Snapshot, SnapshotLayout};
pub use crate::setup::{Setup, SetupError};

use crate::world::World;

pub struct Sim {
    world: World,
}

impl Sim {
    /// Checks the map and the setup, then spawns the population. The map comes first, as
    /// in the final `Sim::new(content, map, setup, seed)`; M3 adds `content` in front.
    pub fn new(map: &MapDef, setup: &Setup, seed: u64) -> Result<Sim, SetupError> {
        let map = map::Map::load(map).map_err(SetupError::Map)?;
        setup.validate(map.bounds()).map_err(SetupError::Setup)?;
        let mut world = World::new(map, setup, seed);
        forces::spawn_population(
            &mut world.agents,
            world.map.bounds(),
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

    pub fn map(&self) -> &map::Map {
        &self.world.map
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
    use crate::testing::{TestMap, wander_setup};

    fn small_setup() -> Setup {
        let mut setup = wander_setup();
        setup.population.count = 200;
        setup
    }

    /// 60 × 40 m.
    fn small_map() -> MapDef {
        TestMap::open(30, 20).build()
    }

    fn hashes(seed: u64, ticks: usize) -> Vec<u64> {
        let mut sim = Sim::new(&small_map(), &small_setup(), seed).unwrap();
        (0..ticks)
            .map(|_| {
                sim.step();
                sim.state_hash()
            })
            .collect()
    }

    #[test]
    fn step_advances_the_clock() {
        let mut sim = Sim::new(&small_map(), &small_setup(), 1).unwrap();
        sim.step();
        sim.step();
        assert_eq!(sim.tick(), Tick(2));
    }

    #[test]
    fn spawns_the_population() {
        let sim = Sim::new(&small_map(), &small_setup(), 1).unwrap();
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
        setup.wander.speed = -1.0;
        match Sim::new(&small_map(), &setup, 1) {
            Err(SetupError::Setup(e)) => assert_eq!(e.field, "wander.speed"),
            other => panic!("expected a setup error, got {:?}", other.err()),
        }
    }

    #[test]
    fn invalid_map_is_rejected_with_every_problem() {
        let mut map = small_map();
        map.cell_size = 0.0;
        map.name = String::new();
        match Sim::new(&map, &small_setup(), 1) {
            Err(SetupError::Map(problems)) => assert_eq!(problems.len(), 2),
            other => panic!("expected map problems, got {:?}", other.err()),
        }
    }

    #[test]
    fn the_map_is_part_of_the_state_hash() {
        let a = Sim::new(&small_map(), &small_setup(), 1).unwrap();
        let mut other = small_map();
        other.terrain[5].replace_range(5..6, "T");
        let b = Sim::new(&other, &small_setup(), 1).unwrap();
        assert_ne!(a.state_hash(), b.state_hash());
    }

    #[test]
    fn agents_move_and_stay_in_bounds() {
        let mut sim = Sim::new(&small_map(), &small_setup(), 7).unwrap();
        let bounds = sim.map().bounds();
        let before = sim.snapshot();
        for _ in 0..400 {
            sim.step();
        }
        assert_ne!(before, sim.snapshot());
        assert!(sim.world.agents.iter().all(|(_, a)| bounds.contains(a.pos)));
    }
}
