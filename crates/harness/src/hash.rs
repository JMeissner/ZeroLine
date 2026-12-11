//! `harness hash`: the state hash at tick 0 and after every tick, for the determinism test.

use std::io::{BufWriter, Write};
use std::path::Path;

use serde::de::DeserializeOwned;
use sim::orders::due;
use sim::{ContentDef, MapDef, MissionSetup, ScheduledCommand, Sim};

/// Reads a JSON file into `T`, with the path in any error.
pub fn load_json<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The content, assembled from `units.json`, `weapons.json`, `movement.json`,
/// `combat.json`, `behavior.json`, `structures.json`, `orders.json`, `territory.json`,
/// `doctrines.json`, `abilities.json` and `air.json` in `dir`.
pub fn load_content(dir: &Path) -> Result<ContentDef, String> {
    Ok(ContentDef {
        units: load_json(&dir.join("units.json"))?,
        weapons: load_json(&dir.join("weapons.json"))?,
        movement: load_json(&dir.join("movement.json"))?,
        combat: load_json(&dir.join("combat.json"))?,
        behavior: load_json(&dir.join("behavior.json"))?,
        structures: load_json(&dir.join("structures.json"))?,
        orders: load_json(&dir.join("orders.json"))?,
        territory: load_json(&dir.join("territory.json"))?,
        doctrines: load_json(&dir.join("doctrines.json"))?,
        abilities: load_json(&dir.join("abilities.json"))?,
        air: load_json(&dir.join("air.json"))?,
    })
}

/// Everything a replay is: seed + content + map + mission + command log.
pub struct Replay {
    pub content: ContentDef,
    pub map: MapDef,
    pub setup: MissionSetup,
    pub commands: Vec<ScheduledCommand>,
    pub seed: u64,
}

impl Replay {
    pub fn load(
        content: &Path,
        map: &Path,
        mission: &Path,
        commands: Option<&Path>,
        seed: u64,
    ) -> Result<Replay, String> {
        Ok(Replay {
            content: load_content(content)?,
            map: load_json(map)?,
            setup: load_json(mission)?,
            commands: commands.map(load_json).transpose()?.unwrap_or_default(),
            seed,
        })
    }
}

/// Prints one hex hash per line: tick 0, then after each of `ticks` steps. A command
/// logged for tick `t` goes into the step that starts at tick `t`.
pub fn print_hashes(replay: &Replay, ticks: u32) -> Result<(), Box<dyn std::error::Error>> {
    let mut out = BufWriter::new(std::io::stdout().lock());
    let mut sim = Sim::new(&replay.content, &replay.map, &replay.setup, replay.seed)?;
    writeln!(out, "{:016x}", sim.state_hash())?;
    for _ in 0..ticks {
        let commands = due(&replay.commands, sim.tick().0);
        let output = sim.step(&commands);
        for event in output.events {
            if let sim::PresentationEvent::CommandRejected { reason, .. } = event {
                eprintln!("tick {}: command rejected: {reason}", sim.tick().0 - 1);
            }
        }
        writeln!(out, "{:016x}", sim.state_hash())?;
    }
    out.flush()?;
    Ok(())
}
