//! The WASM boundary. Conversions only; no logic.

use serde::{Deserialize, Serialize};
use sim::{
    Catalog, Command, ContentDef, MapDef, MissionSetup, Sim, SnapshotLayout, TickOutput, View,
};
use tsify::{Ts, Tsify};
use wasm_bindgen::prelude::*;

/// What the client shows about the running simulation.
#[derive(Serialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct SimStatus {
    pub tick: u32,
    pub agent_count: u32,
    /// `state_hash` as 16 lowercase hex digits.
    pub state_hash: String,
}

/// The commands for one `step`: a plain array on the JS side.
#[derive(Deserialize, Tsify)]
#[serde(transparent)]
pub struct CommandBatch(pub Vec<Command>);

#[wasm_bindgen]
pub struct SimHandle(Sim);

#[wasm_bindgen]
impl SimHandle {
    /// Fails with the setup error's message: one content or map problem per line, or a
    /// mission field (for example `setup.start.squads[2].unit: …`).
    #[wasm_bindgen(constructor)]
    pub fn new(
        content: &Ts<ContentDef>,
        map: &Ts<MapDef>,
        setup: &Ts<MissionSetup>,
        seed: u64,
    ) -> Result<SimHandle, JsError> {
        let content = content.to_rust()?;
        let map = map.to_rust()?;
        let setup = setup.to_rust()?;
        Ok(SimHandle(Sim::new(&content, &map, &setup, seed)?))
    }

    /// One tick, applying `commands` first. Returns the tick's presentation events that
    /// `view` may get (a death in its fog isn't reported to it).
    pub fn step(
        &mut self,
        commands: &Ts<CommandBatch>,
        view: &Ts<View>,
    ) -> Result<Ts<TickOutput>, JsError> {
        let CommandBatch(commands) = commands.to_rust()?;
        let view = view.to_rust()?;
        Ok(self.0.step(&commands).events_for(view).into_ts()?)
    }

    /// Display data for the client (unit names, sizes, costs, structures) and the mission's
    /// rules, from the validated content and mission.
    pub fn catalog(&self) -> Result<Ts<Catalog>, JsError> {
        Ok(self.0.catalog().into_ts()?)
    }

    /// Living agents of both sides (a snapshot holds only what its view sees). Cheap, unlike
    /// `status`, which hashes the whole state.
    #[wasm_bindgen(js_name = agentCount)]
    pub fn agent_count(&self) -> Result<u32, JsError> {
        Ok(u32::try_from(self.0.agent_count())?)
    }

    #[wasm_bindgen(js_name = stateHash)]
    pub fn state_hash(&self) -> u64 {
        self.0.state_hash()
    }

    pub fn status(&self) -> Result<Ts<SimStatus>, JsError> {
        let status = SimStatus {
            tick: self.0.tick().0,
            agent_count: u32::try_from(self.0.agent_count())?,
            state_hash: format!("{:016x}", self.0.state_hash()),
        };
        Ok(status.into_ts()?)
    }

    /// How the battle ended and how it went, once it's resolved (`undefined` before).
    pub fn result(&self) -> Result<Option<Ts<sim::mission::MissionResult>>, JsError> {
        Ok(self.0.result().map(|r| r.into_ts()).transpose()?)
    }

    /// The packed snapshot for `view` (layout: `snapshotLayout()`), fog-filtered, copied
    /// into a fresh `Uint8Array` that the worker can transfer to the main thread.
    pub fn snapshot(&self, view: &Ts<View>) -> Result<Vec<u8>, JsError> {
        Ok(self.0.snapshot(view.to_rust()?).into_bytes())
    }
}

/// The mission a map without missions of its own is played with (the map editor's Test
/// play): made from `content/missions/starter.json`. Fails when the map doesn't load.
#[wasm_bindgen(js_name = starterMission)]
pub fn starter_mission(
    map: &Ts<MapDef>,
    template: &Ts<sim::setup::StarterTemplate>,
) -> Result<Ts<MissionSetup>, JsError> {
    let map =
        sim::map::Map::load(&map.to_rust()?).map_err(|_| JsError::new("the map has errors"))?;
    Ok(sim::setup::starter(&map, &template.to_rust()?).into_ts()?)
}

/// Where each field sits in a packed snapshot. The client's only source for the layout.
#[wasm_bindgen(js_name = snapshotLayout)]
pub fn snapshot_layout() -> Result<Ts<SnapshotLayout>, JsError> {
    Ok(SnapshotLayout::CURRENT.into_ts()?)
}

/// Simulation ticks per second of game time (20). The worker multiplies it by the speed.
#[wasm_bindgen(js_name = ticksPerSecond)]
pub fn ticks_per_second() -> u32 {
    sim::core::clock::TICKS_PER_SECOND
}
