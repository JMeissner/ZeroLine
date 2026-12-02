#[cfg(test)]
mod balance;
mod battle;
mod hash;
mod import_map;
mod overrides;
mod respond;
mod sweep;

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
        /// The content directory (units, weapons, movement and combat JSON), e.g. content.
        #[arg(long)]
        content: PathBuf,
        /// Map JSON, for example content/maps/river-town.json.
        #[arg(long)]
        map: PathBuf,
        /// Mission JSON, for example content/debug/river-crossing.json.
        #[arg(long)]
        mission: PathBuf,
        /// A command log (`[{ "tick": …, "command": … }]`), applied at its ticks.
        #[arg(long)]
        commands: Option<PathBuf>,
        #[arg(long)]
        seed: u64,
        #[arg(long)]
        ticks: u32,
    },
    /// Run one mission over many seeds and print who won (one line per seed, then a summary).
    Battle(battle::BattleArgs),
    /// Run `battle` once per value of one content or mission value and print a row per value.
    Sweep {
        #[command(flatten)]
        battle: battle::BattleArgs,
        /// The value to vary and its values, for example
        /// `weapons.at_launcher.range=110,130,150` (paths as in --set).
        #[arg(long, value_parser = sweep::parse_vary)]
        vary: sweep::Vary,
        /// A unit id whose ledger line each row shows, for example `at_team`.
        #[arg(long)]
        watch: Option<String>,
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
            content,
            map,
            mission,
            commands,
            seed,
            ticks,
        } => {
            let replay = hash::Replay::load(&content, &map, &mission, commands.as_deref(), seed);
            let result = replay
                .map_err(Into::into)
                .and_then(|replay| hash::print_hashes(&replay, ticks));
            match result {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::FAILURE
                }
            }
        }
        Command::Battle(args) => report(battle::run(&args)),
        Command::Sweep {
            battle,
            vary,
            watch,
        } => report(sweep::run(&battle, &vary.0, watch.as_deref())),
        Command::ImportMap { path, out, check } => {
            if import_map::run(&path, out.as_deref(), check) {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
    }
}

fn report(result: Result<(), Box<dyn std::error::Error>>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
