use std::io::{BufWriter, Write};

use clap::{Parser, Subcommand};
use sim::Sim;

#[derive(Parser)]
#[command(name = "harness", about = "ZeroLine headless tools")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Step a simulation and print its state hash after every tick (one hex value per line).
    Hash {
        #[arg(long)]
        seed: u64,
        #[arg(long)]
        ticks: u32,
    },
}

fn main() -> std::io::Result<()> {
    match Cli::parse().command {
        Command::Hash { seed, ticks } => print_hashes(seed, ticks),
    }
}

fn print_hashes(seed: u64, ticks: u32) -> std::io::Result<()> {
    let mut out = BufWriter::new(std::io::stdout().lock());
    let mut sim = Sim::new(seed);
    for _ in 0..ticks {
        sim.step();
        writeln!(out, "{:016x}", sim.state_hash())?;
    }
    out.flush()
}
