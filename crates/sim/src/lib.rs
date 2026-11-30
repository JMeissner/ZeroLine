//! ZeroLine simulation core: pure and deterministic. No I/O, no time, no rendering.
//!
//! The public API is `Sim::new`, `step`, `catalog`, `snapshot` and `state_hash`. Commands
//! are the only input; snapshots and presentation events the only output. A snapshot is
//! fog-filtered for a `View`, and so are the events (`TickOutput::events_for`). See
//! docs/architecture.md §2.4 and docs/plans/m9-abilities.md.

pub mod abilities;
pub mod ai;
pub mod behavior;
pub mod combat;
pub mod content;
pub mod core;
pub mod economy;
pub mod forces;
pub mod map;
pub mod mission;
pub mod morale;
pub mod movement;
pub mod orders;
pub mod output;
mod pipeline;
pub mod setup;
pub mod territory;
#[cfg(test)]
mod testing;
pub mod vision;
mod world;
pub mod zones;

pub use crate::content::{Catalog, ContentDef};
pub use crate::core::clock::Tick;
pub use crate::map::MapDef;
pub use crate::mission::Phase;
pub use crate::orders::{Command, Order, Place, PlayerId, ScheduledCommand, Target};
pub use crate::output::{PresentationEvent, Snapshot, SnapshotLayout, TickOutput, View};
pub use crate::setup::{MissionSetup, SetupError, Start};

use crate::core::events::EventQueue;
use crate::world::World;

#[derive(Clone, Debug)]
pub struct Sim {
    world: World,
}

impl Sim {
    /// Checks the content, the map and the mission (in that order), then spawns the squads
    /// a battle starts with (none for a mission that starts in prep).
    pub fn new(
        content: &ContentDef,
        map: &MapDef,
        setup: &MissionSetup,
        seed: u64,
    ) -> Result<Sim, SetupError> {
        let content = content::Content::load(content).map_err(SetupError::Content)?;
        let map = map::Map::load(map).map_err(SetupError::Map)?;
        let (mission, groups) = setup.validate(&content, &map).map_err(SetupError::Setup)?;
        let mut w = World::new(content, map, mission, seed);
        forces::spawn_groups(
            &groups,
            "start.squads",
            &w.content,
            &w.map,
            &mut w.rng,
            &mut w.forces,
        )
        .map_err(SetupError::Setup)?;
        // Fields for the setup's orders, so the first snapshot's statuses are right.
        movement::flow_fields::update(
            &mut w.flow_fields,
            &w.map,
            &w.content,
            &w.forces.squads,
            &w.mission.home,
            &w.zones,
            &EventQueue::default(),
        );
        w.spatial.rebuild(w.forces.bodies(&w.content));
        w.rosters.rebuild(&w.forces.agents);
        w.territory.recount(&w.forces, &w.map);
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

    /// Display data for the client: units, weapons, movement classes, structures, the
    /// sight grid, and the mission's rules.
    pub fn catalog(&self) -> Catalog {
        Catalog::new(
            &self.world.content,
            self.world.vision.info(),
            &self.world.mission,
        )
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

    /// Prep, or the assault and when it started.
    pub fn phase(&self) -> Phase {
        self.world.phase
    }

    /// The player's budget left.
    pub fn budget(&self) -> u32 {
        self.world.economy.budget()
    }

    /// `side`'s command points.
    pub fn command_points(&self, side: forces::Side) -> u32 {
        self.world.economy.points(side)
    }

    /// The strikes in flight, in store order (for the harness and tests).
    pub fn strikes(&self) -> impl Iterator<Item = &abilities::Strike> {
        self.world.abilities.strikes().map(|(_, s)| s)
    }

    /// The mission's rules.
    pub fn mission(&self) -> &mission::Mission {
        &self.world.mission
    }

    /// The zones, read-only.
    pub fn zones(&self) -> &zones::Zones {
        &self.world.zones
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

    /// Each side's home: where its shaken squads go when it holds no safe sector.
    pub fn home(&self) -> &forces::PerSide<core::math::Vec2> {
        &self.world.mission.home
    }

    /// Who holds each sector, and the momentum.
    pub fn territory(&self) -> &territory::Territory {
        &self.world.territory
    }

    /// The enemy commander's plan, as the defender knows it (the snapshot's intel).
    pub fn intel(&self) -> ai::Intel {
        self.world.commander.intel()
    }

    /// The scores of every candidate target as the enemy commander would weigh them now
    /// (the AI debug channel, for `harness battle --explain`). Empty for a scripted attack.
    pub fn explain(&self) -> Vec<ai::scoring::Scores> {
        let w = &self.world;
        ai::explain(
            &w.commander,
            &ai::Reads {
                forces: &w.forces,
                rosters: &w.rosters,
                zones: &w.zones,
                vision: &w.vision,
                territory: &w.territory,
                map: &w.map,
                mission: &w.mission,
                content: &w.content,
                economy: &w.economy,
                abilities: &w.abilities,
                phase: w.phase,
                waves: w.waves,
                clock: w.clock,
            },
        )
    }

    /// The wave clock.
    pub fn waves(&self) -> mission::Waves {
        self.world.waves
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
