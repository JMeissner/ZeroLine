mod hash;
mod import_map;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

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
        /// Map JSON, for example content/maps/river-town.json.
        #[arg(long)]
        map: PathBuf,
        /// Setup JSON, for example content/debug/wander.json.
        #[arg(long)]
        setup: PathBuf,
        #[arg(long)]
        seed: u64,
        #[arg(long)]
        ticks: u32,
    },
    /// Convert Tiled maps (.tmj) into content/maps/<name>.json.
    ImportMap {
        /// A .tmj file, or a directory: every .tmj directly inside it.
        path: PathBuf,
        /// Where to write the map (a single file only). Default: content/maps/<file stem>.json.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Don't write; fail if the file on disk differs from a fresh import.
        #[arg(long)]
        check: bool,
    },
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Hash {
            map,
            setup,
            seed,
            ticks,
        } => {
            let result = hash::load_json(&map)
                .and_then(|map| Ok((map, hash::load_json(&setup)?)))
                .map_err(Into::into)
                .and_then(|(map, setup)| hash::print_hashes(&map, &setup, seed, ticks));
            match result {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::FAILURE
                }
            }
        }
        Command::ImportMap { path, out, check } => {
            if import_map::run(&path, out.as_deref(), check) {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
    }
}
