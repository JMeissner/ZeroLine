//! The WASM boundary. Conversions only; no logic.

use serde::Serialize;
use sim::Sim;
use tsify::{Ts, Tsify};
use wasm_bindgen::prelude::*;

/// What the client shows about the running simulation.
#[derive(Serialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct SimStatus {
    pub tick: u32,
    /// `state_hash` as 16 lowercase hex digits.
    pub state_hash: String,
}

#[wasm_bindgen]
pub struct SimHandle(Sim);

#[wasm_bindgen]
impl SimHandle {
    #[wasm_bindgen(constructor)]
    pub fn new(seed: u64) -> SimHandle {
        SimHandle(Sim::new(seed))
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
            state_hash: format!("{:016x}", self.0.state_hash()),
        };
        Ok(status.into_ts()?)
    }
}
