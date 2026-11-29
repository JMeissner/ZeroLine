//! The WASM boundary. Conversions only; no logic.

use serde::Serialize;
use sim::{MapDef, Setup, Sim, SnapshotLayout};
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

#[wasm_bindgen]
pub struct SimHandle(Sim);

#[wasm_bindgen]
impl SimHandle {
    /// Fails with the setup error's message: one map problem per line, or a setup field
    /// (for example `setup.wander.speed: …`).
    #[wasm_bindgen(constructor)]
    pub fn new(map: &Ts<MapDef>, setup: &Ts<Setup>, seed: u64) -> Result<SimHandle, JsError> {
        let map = map.to_rust()?;
        let setup = setup.to_rust()?;
        Ok(SimHandle(Sim::new(&map, &setup, seed)?))
    }

    pub fn step(&mut self) {
        self.0.step();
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

    /// The packed snapshot (layout: `snapshotLayout()`), copied into a fresh `Uint8Array`
    /// that the worker can transfer to the main thread.
    pub fn snapshot(&self) -> Vec<u8> {
        self.0.snapshot().into_bytes()
    }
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
