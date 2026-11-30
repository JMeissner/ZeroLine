mod battle;
mod hash;
mod import_map;
mod respond;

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
    Battle {
        /// The content directory (units, weapons, movement and combat JSON), e.g. content.
        #[arg(long)]
        content: PathBuf,
        /// Map JSON, for example content/maps/river-town.json.
        #[arg(long)]
        map: PathBuf,
        /// Mission JSON, for example content/debug/river-battle.json.
        #[arg(long)]
        mission: PathBuf,
        /// A command log applied on every seed, for example the defense a mission's prep
        /// buys (content/missions/river-town.defense.json).
        #[arg(long)]
        commands: Option<PathBuf>,
        /// A defense that reads the enemy commander's reports: on each `Massing`, the
        /// reserve squads it names go to its zone for the named sector, for example
        /// content/missions/river-town.respond.json.
        #[arg(long)]
        respond: Option<PathBuf>,
        /// Print the candidates' scores whenever the commander picks a new target.
        #[arg(long)]
        explain: bool,
        /// Drop a side's abilities from the mission (`defender` or `attacker`; repeatable),
        /// to compare with and without.
        #[arg(long = "without-abilities", value_parser = battle::parse_side)]
        without_abilities: Vec<sim::forces::Side>,
        /// A seed or an inclusive range, for example 1..50.
        #[arg(long, default_value = "1..20", value_parser = battle::parse_seeds)]
        seeds: std::ops::RangeInclusive<u64>,
        /// Game seconds of the assault before a battle counts as a draw (unresolved, with an
        /// objective). Default: the objective's seconds plus 10, or 300 without one.
        #[arg(long)]
        seconds: Option<u32>,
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
        Command::Battle {
            content,
            map,
            mission,
            commands,
            respond,
            explain,
            without_abilities,
            seeds,
            seconds,
        } => match battle::run(
            &content,
            &map,
            &mission,
            commands.as_deref(),
            respond.as_deref(),
            explain,
            &without_abilities,
            seeds,
            seconds,
        ) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        },
        Command::ImportMap { path, out, check } => {
            if import_map::run(&path, out.as_deref(), check) {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
    }
}
