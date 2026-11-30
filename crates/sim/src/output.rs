//! What leaves the simulation: the packed snapshot, the tick's presentation events, and
//! the state hash.

mod events;
mod hash;
mod snapshot;

pub use events::PresentationEvent;
pub use hash::state_hash;
pub use snapshot::{
    AgentLayout, AgentRecord, DestructibleLayout, DestructibleRecord, FogLayout, HeaderLayout,
    NO_WAVE, SectorLayout, SectorRecord, Snapshot, SnapshotLayout, Sources, SquadLayout,
    SquadRecord, StructureLayout, StructureRecord, View, Visual, ZoneLayout, ZoneRecord, pack,
    side_of,
};

use serde::Serialize;

use crate::behavior;
use crate::world::{Events, World};

/// What one `step` reports, besides the snapshot.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct TickOutput {
    pub events: Vec<PresentationEvent>,
}

/// The world as `view` may see it: statuses derived, then packed.
pub fn snapshot(w: &World, view: View) -> Snapshot {
    let summaries = behavior::summarize(&behavior::Picture {
        agents: &w.forces.agents,
        squads: &w.forces.squads,
        stances: &w.behavior.stances,
        fields: &w.flow_fields,
        map: &w.map,
        content: &w.content,
        home: &w.mission.home,
        zones: &w.zones,
    });
    let sources = Sources {
        clock: w.clock,
        forces: &w.forces,
        summaries: &summaries,
        stances: &w.behavior.stances,
        map: &w.map,
        vision: &w.vision,
        content: &w.content,
        home: &w.mission.home,
        zones: &w.zones,
        phase: w.phase,
        player: w.mission.player,
        budget: w.economy.budget(),
        mission: &w.mission,
        territory: &w.territory,
        waves: w.waves,
        intel: w.commander.intel(),
    };
    pack(&sources, view)
}

/// Takes the tick's presentation events and clears every queue for the next tick.
pub fn collect(events: &mut Events) -> TickOutput {
    events.start_assault.clear();
    events.deploy.clear();
    events.withdraw.clear();
    events.build.clear();
    events.clear.clear();
    events.mine_spent.clear();
    events.demolish.clear();
    events.map_changed.clear();
    events.explosions.clear();
    events.hits.clear();
    events.deaths.clear();
    events.broke.clear();
    events.commander.clear();
    TickOutput {
        events: events.out.drain().collect(),
    }
}

#[cfg(test)]
mod prep_tests;
#[cfg(test)]
mod tests;
