//! `harness hash`: the state hash at tick 0 and after every tick, for the determinism test.

use std::io::{BufWriter, Write};
use std::path::Path;

use serde::de::DeserializeOwned;
use sim::{MapDef, Setup, Sim};

/// Reads a JSON file into `T`, with the path in any error.
pub fn load_json<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Prints one hex hash per line: tick 0, then after each of `ticks` steps.
pub fn print_hashes(
    map: &MapDef,
    setup: &Setup,
    seed: u64,
    ticks: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut out = BufWriter::new(std::io::stdout().lock());
    let mut sim = Sim::new(map, setup, seed)?;
    writeln!(out, "{:016x}", sim.state_hash())?;
    for _ in 0..ticks {
        sim.step();
        writeln!(out, "{:016x}", sim.state_hash())?;
    }
    out.flush()?;
    Ok(())
}
