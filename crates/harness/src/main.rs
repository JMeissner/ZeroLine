use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use sim::{Setup, Sim};

#[derive(Parser)]
#[command(name = "harness", about = "ZeroLine headless tools")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print the state hash at tick 0 and after every tick (one hex value per line).
    Hash {
        /// Setup JSON, for example content/debug/wander.json.
        #[arg(long)]
        setup: PathBuf,
        #[arg(long)]
        seed: u64,
        #[arg(long)]
        ticks: u32,
    },
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    match Cli::parse().command {
        Command::Hash { setup, seed, ticks } => print_hashes(&load_setup(&setup)?, seed, ticks),
    }
}

fn load_setup(path: &Path) -> Result<Setup, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn print_hashes(setup: &Setup, seed: u64, ticks: u32) -> Result<(), Box<dyn std::error::Error>> {
    let mut out = BufWriter::new(std::io::stdout().lock());
    let mut sim = Sim::new(setup, seed)?;
    writeln!(out, "{:016x}", sim.state_hash())?;
    for _ in 0..ticks {
        sim.step();
        writeln!(out, "{:016x}", sim.state_hash())?;
    }
    out.flush()?;
    Ok(())
}
