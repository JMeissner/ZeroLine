//! ZeroLine simulation core: pure and deterministic. No I/O, no time, no rendering.
//!
//! The public API is `Sim::new`, `step`, `catalog`, `snapshot` and `state_hash`. Commands
//! are the only input; snapshots and presentation events the only output. A snapshot is
//! fog-filtered for a `View`. See docs/architecture.md §2.4 and
//! docs/plans/m5-behavior-morale.md.

pub mod behavior;
pub mod combat;
pub mod content;
pub mod core;
pub mod forces;
pub mod map;
pub mod morale;
pub mod movement;
pub mod orders;
pub mod output;
mod pipeline;
pub mod setup;
#[cfg(test)]
mod testing;
pub mod vision;
mod world;

pub use crate::content::{Catalog, ContentDef};
pub use crate::core::clock::Tick;
pub use crate::map::MapDef;
pub use crate::orders::{Command, Order, PlayerId, ScheduledCommand};
pub use crate::output::{PresentationEvent, Snapshot, SnapshotLayout, TickOutput, View};
pub use crate::setup::{Setup, SetupError};

use crate::core::events::EventQueue;
use crate::world::World;

#[derive(Clone, Debug)]
pub struct Sim {
    world: World,
}

impl Sim {
    /// Checks the content, the map and the setup (in that order), then spawns the squads.
    pub fn new(
        content: &ContentDef,
        map: &MapDef,
        setup: &Setup,
        seed: u64,
    ) -> Result<Sim, SetupError> {
        let content = content::Content::load(content).map_err(SetupError::Content)?;
        let map = map::Map::load(map).map_err(SetupError::Map)?;
        setup.validate(&content, &map).map_err(SetupError::Setup)?;
        let mut w = World::new(content, map, setup.rally, seed);
        forces::spawn_groups(setup, &w.content, &w.map, &mut w.rng, &mut w.forces)
            .map_err(SetupError::Setup)?;
        // Fields for the setup's orders, so the first snapshot's statuses are right.
        movement::flow_fields::update(
            &mut w.flow_fields,
            &w.map,
            &w.content,
            &w.forces.squads,
            &w.rally,
            &EventQueue::default(),
        );
        w.spatial.rebuild(w.forces.bodies(&w.content));
        w.rosters.rebuild(&w.forces.agents);
        vision::init(
            &mut w.vision,
            &w.map,
            &w.forces.squads,
            &w.rosters,
            &w.behavior.stances,
            &w.content,
        );
        Ok(Sim { world: w })
    }

    /// Advance the simulation by one tick (50 ms of game time), applying `commands` first.
    pub fn step(&mut self, commands: &[Command]) -> TickOutput {
        pipeline::step(&mut self.world, commands)
    }

    /// Display data for the client: units, weapons, movement classes, the sight grid.
    pub fn catalog(&self) -> Catalog {
        Catalog::new(&self.world.content, self.world.vision.info())
    }

    /// The world as `view` may see it.
    pub fn snapshot(&self, view: View) -> Snapshot {
        output::snapshot(&self.world, view)
    }

    /// Hash of the full simulation state, for native-vs-WASM determinism checks.
    pub fn state_hash(&self) -> u64 {
        output::state_hash(&self.world)
    }

    pub fn tick(&self) -> Tick {
        self.world.clock
    }

    pub fn agent_count(&self) -> usize {
        self.world.forces.agents.len()
    }

    pub fn map(&self) -> &map::Map {
        &self.world.map
    }

    /// The forces, read-only (for the bench and tests).
    pub fn forces(&self) -> &forces::Forces {
        &self.world.forces
    }

    /// Each soldier's stance, read-only (for tests and the bench).
    pub fn stances(&self) -> &behavior::Stances {
        &self.world.behavior.stances
    }

    /// Aims and candidate targets, read-only (for the bench).
    pub fn combat(&self) -> &combat::Combat {
        &self.world.combat
    }

    /// Each side's rally point.
    pub fn rally(&self) -> &forces::PerSide<core::math::Vec2> {
        &self.world.rally
    }

    /// The loaded content (the harness and tests read weapon ranges from it).
    pub fn content(&self) -> &content::Content {
        &self.world.content
    }

    /// How many flow fields are cached (for the bench and tests).
    pub fn flow_field_count(&self) -> usize {
        self.world.flow_fields.len()
    }
}

#[cfg(test)]
mod tests;
