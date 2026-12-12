//! What leaves the simulation: the packed snapshot, the tick's presentation events (with who
//! may get each), and the state hash.

mod audience;
mod events;
mod hash;
mod snapshot;

pub use audience::Audience;
pub use events::PresentationEvent;
pub use hash::state_hash;
pub use snapshot::{
    AbilityLayout, AbilityRecord, AgentLayout, AgentRecord, AircraftLayout, CommandRecord,
    DestructibleLayout, DestructibleRecord, EffectLayout, EffectRecord, FogLayout, HeaderLayout,
    INCOMING_TICKS, IncomingLayout, IncomingRecord, MarkLayout, Mount, NO_CLOCK, NO_WAVE,
    SectorLayout, SectorRecord, Snapshot, SnapshotLayout, Sources, SquadLayout, SquadPost,
    SquadRecord, StrikeLayout, StrikeRecord, StructureLayout, StructureRecord, View, Visual,
    ZoneLayout, ZoneRecord, pack, side_of,
};

use serde::Serialize;

use crate::behavior;
use crate::map::Map;
use crate::mission::Mission;
use crate::vision::Vision;
use crate::world::{Events, World};

/// What one `step` reports, besides the snapshot: every event, for `View::All`. A side's
/// client gets `events_for` its view.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct TickOutput {
    pub events: Vec<PresentationEvent>,
    /// Per event: who may get it (plan M9, Decision 11).
    #[serde(skip)]
    pub audience: Vec<Audience>,
}

impl TickOutput {
    /// The events `view` may get, in order. `View::All` gets every one.
    #[must_use]
    pub fn events_for(&self, view: View) -> TickOutput {
        let (events, audience) = self
            .events
            .iter()
            .zip(&self.audience)
            .filter(|(_, a)| a.reaches(view))
            .map(|(e, a)| (e.clone(), *a))
            .unzip();
        TickOutput { events, audience }
    }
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
        marks: w.commander.marks(),
        economy: &w.economy,
        abilities: &w.abilities,
        effects: &w.effects,
        charges: &w.charges,
        combat: &w.combat,
        air: &w.air,
    };
    pack(&sources, view)
}

/// Takes the tick's presentation events, stamps who may get each from the fog at the end of
/// the tick, and clears every queue for the next tick.
pub fn collect(events: &mut Events, vision: &Vision, map: &Map, mission: &Mission) -> TickOutput {
    events.start_assault.clear();
    events.deploy.clear();
    events.withdraw.clear();
    events.build.clear();
    events.clear.clear();
    events.mine_spent.clear();
    events.work.clear();
    events.demolish.clear();
    events.cast.clear();
    events.launches.clear();
    events.handling.clear();
    events.embarks.clear();
    events.boarded.clear();
    events.landings.clear();
    events.air_hits.clear();
    events.map_changed.clear();
    events.explosions.clear();
    events.collapses.clear();
    events.hits.clear();
    events.fired.clear();
    events.deaths.clear();
    events.broke.clear();
    events.verdicts.clear();
    events.commander.clear();
    let events: Vec<PresentationEvent> = events.out.drain().collect();
    let audience = events
        .iter()
        .map(|e| audience::of(e, vision, map, mission.player))
        .collect();
    TickOutput { events, audience }
}

#[cfg(test)]
mod ability_tests;
#[cfg(test)]
mod objective_tests;
#[cfg(test)]
mod post_tests;
#[cfg(test)]
mod prep_tests;
#[cfg(test)]
mod tests;
