//! ZeroLine simulation core: pure and deterministic. No I/O, no time, no rendering.
//!
//! The public API is `Sim::new`, `step`, `catalog`, `snapshot` and `state_hash`. Commands
//! are the only input; snapshots and presentation events the only output. A snapshot is
//! fog-filtered for a `View`, and so are the events (`TickOutput::events_for`). See
//! docs/architecture.md §2.4 and docs/plans/m9-abilities.md.

pub mod abilities;
pub mod ai;
pub mod air;
pub mod bases;
pub mod behavior;
pub mod combat;
pub mod construction;
pub mod content;
pub mod core;
pub mod demolition;
pub mod forces;
pub mod map;
pub mod mission;
pub mod morale;
pub mod movement;
pub mod objectives;
pub mod orders;
pub mod output;
mod pipeline;
pub mod profile;
pub mod record;
pub mod score;
pub mod setup;
pub mod supplies;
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
        place_command_post(&mut w);
        forces::spawn_groups(
            &groups,
            "start.squads",
            &w.content,
            &w.map,
            &mut w.rng,
            &mut w.forces,
        )
        .map_err(SetupError::Setup)?;
        place_assets(&mut w, &setup.abilities).map_err(SetupError::Setup)?;
        if let Start::Prep(prep) = &setup.start {
            place_defense(&mut w, &prep.defense).map_err(SetupError::Setup)?;
        }
        // Fields for the setup's orders, so the first snapshot's statuses are right.
        movement::flow_fields::update(
            &mut w.flow_fields,
            &w.map,
            &w.content,
            &w.forces,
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
            &w.forces.agents,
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
            &self.world.map,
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

    /// Prep, the assault and when it started, or how it was resolved.
    pub fn phase(&self) -> Phase {
        self.world.phase
    }

    /// How the battle ended and how it went, once it's resolved (derived from the frozen
    /// world, as `MissionResolved` reported it).
    pub fn result(&self) -> Option<mission::MissionResult> {
        let w = &self.world;
        mission::result(
            w.phase,
            &mission::ResolveReads {
                mission: &w.mission,
                record: &w.record,
                territory: &w.territory,
                forces: &w.forces,
                map: &w.map,
                supplies: &w.supplies,
                clock: w.clock,
            },
        )
    }

    /// Each side's work on each bridge (for the harness and tests).
    pub fn charges(&self) -> &demolition::Charges {
        &self.world.charges
    }

    /// The record of the battle so far.
    pub fn record(&self) -> &record::Record {
        &self.world.record
    }

    /// The player's defense standing now, in the setup's format.
    pub fn defense(&self) -> setup::Defense {
        let w = &self.world;
        mission::report_defense(&mission::DefenseReads {
            side: w.mission.player,
            zones: &w.zones,
            squads: &w.forces.squads,
            rosters: &w.rosters,
            deploying: &w.events.deploy,
            map: &w.map,
            content: &w.content,
            sold: &w.mission.structures,
        })
    }

    /// The player's Supplies left: its budget, in prep.
    pub fn budget(&self) -> u32 {
        let w = &self.world;
        w.supplies.stock(w.mission.player)
    }

    /// What each side has, earned and spent.
    pub fn supplies(&self) -> &supplies::Supplies {
        &self.world.supplies
    }

    /// What the asset `id` has done with `ability`: when it may fire it again, how often it
    /// has (for the harness and tests).
    pub fn asset_use(
        &self,
        id: core::ids::StructureId,
        ability: core::ids::AbilityDefId,
    ) -> abilities::AssetUse {
        self.world.abilities.asset(id, ability)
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

    /// The doctrine the enemy commander plays now, and why it picked it (the AI debug
    /// channel, for `harness battle --ai`): `None` for a scripted attack and before it has
    /// squads to command.
    pub fn doctrine(&self) -> Option<(content::DoctrineTuning, ai::Why)> {
        match &self.world.commander {
            ai::Commander::Commanded { doctrine, .. } => match doctrine.course() {
                ai::Course::Playing { why, .. } => Some((doctrine.tuning().clone(), why)),
                ai::Course::Changing { .. } => Some((doctrine.tuning().clone(), ai::Why::Change)),
                ai::Course::Starting => None,
            },
            ai::Commander::Scripted => None,
        }
    }

    /// The scores of every candidate target as the enemy commander would weigh them now
    /// (the AI debug channel, for `harness battle --explain`). Empty for a scripted attack.
    pub fn explain(&self) -> Vec<ai::scoring::Scores> {
        let w = &self.world;
        ai::explain(
            &w.commander,
            &ai::Reads {
                forces: &w.forces,
                combat: &w.combat,
                rosters: &w.rosters,
                zones: &w.zones,
                vision: &w.vision,
                territory: &w.territory,
                map: &w.map,
                mission: &w.mission,
                content: &w.content,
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

/// Builds the mission's command post before anything else stands. The setup checked its site.
fn place_command_post(w: &mut World) {
    let Some(post) = w.mission.command_post else {
        return;
    };
    w.events.build.push(core::events::Build {
        def: post.def,
        side: post.side,
        footprint: post.footprint,
        start: core::events::StructureStart::Placed,
    });
    map::build(
        &mut w.map,
        &w.content,
        &w.events.build,
        &w.events.clear,
        &EventQueue::default(),
        &w.events.mine_spent,
        &mut w.events.map_changed,
    );
    w.events.build.clear();
}

/// Places each side's assets the mission gives it (plan M15, Decision 9) before the first
/// tick, and builds them.
fn place_assets(w: &mut World, abilities: &setup::AbilitiesDef) -> Result<(), setup::FieldError> {
    for side in forces::Side::BOTH {
        let Some(def) = abilities.of(side).filter(|d| !d.assets.is_empty()) else {
            continue;
        };
        let reads = orders::Reads {
            content: &w.content,
            map: &w.map,
            mission: &w.mission,
            phase: w.phase,
            abilities: &w.abilities,
            momentum: w.territory.momentum(),
            charges: &w.charges,
            clock: w.clock,
            rosters: &w.rosters,
            territory: &w.territory,
        };
        let mut writes = orders::Writes {
            squads: &mut w.forces.squads,
            zones: &mut w.zones,
            supplies: &mut w.supplies,
            events: &mut w.events,
        };
        orders::place_assets(&def.assets, side, &reads, &mut writes)?;
        map::build(
            &mut w.map,
            &w.content,
            &w.events.build,
            &w.events.clear,
            &EventQueue::default(),
            &w.events.mine_spent,
            &mut w.events.map_changed,
        );
        w.events.build.clear();
    }
    Ok(())
}

/// Places a prep mission's defense before the first tick, through the order checks, and
/// spawns and builds it. The map changes stay queued, so the first tick rebuilds what reads
/// them (territory's borders, flow fields).
fn place_defense(w: &mut World, defense: &setup::Defense) -> Result<(), setup::FieldError> {
    if defense.is_empty() {
        return Ok(());
    }
    let reads = orders::Reads {
        content: &w.content,
        map: &w.map,
        mission: &w.mission,
        phase: w.phase,
        abilities: &w.abilities,
        momentum: w.territory.momentum(),
        charges: &w.charges,
        clock: w.clock,
        rosters: &w.rosters,
        territory: &w.territory,
    };
    let mut writes = orders::Writes {
        squads: &mut w.forces.squads,
        zones: &mut w.zones,
        supplies: &mut w.supplies,
        events: &mut w.events,
    };
    orders::place_defense(defense, w.mission.player, &reads, &mut writes)?;
    forces::deploy(
        &w.events.deploy,
        &forces::DeployReads {
            zones: &w.zones,
            content: &w.content,
            map: &w.map,
            home: &w.mission.home,
        },
        &mut w.rng,
        &mut w.forces,
        &mut w.events.out,
    );
    map::build(
        &mut w.map,
        &w.content,
        &w.events.build,
        &w.events.clear,
        &EventQueue::default(),
        &w.events.mine_spent,
        &mut w.events.map_changed,
    );
    w.events.deploy.clear();
    w.events.build.clear();
    Ok(())
}

#[cfg(test)]
mod tests;
