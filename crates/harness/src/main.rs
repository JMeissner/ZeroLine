#[cfg(test)]
mod balance;
mod battle;
mod hash;
mod maps;
mod missions;
mod overrides;
#[cfg(feature = "profile")]
mod profile;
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
    /// Run one seed of a mission and time the tick system by system (build with
    /// `--features profile`).
    #[cfg(feature = "profile")]
    Profile {
        #[command(flatten)]
        battle: battle::BattleArgs,
        /// Seconds of game time per progress line.
        #[arg(long, default_value_t = 60)]
        window: u32,
        /// How many of the worst ticks to list.
        #[arg(long, default_value_t = 12)]
        top: usize,
    },
    /// Build and check vector map sources (maps-src/*.map.json).
    #[command(subcommand)]
    Map(maps::MapCommand),
    /// Make, check and describe missions (content/missions/<map>/<id>.json).
    #[command(subcommand)]
    Mission(missions::MissionCommand),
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
        #[cfg(feature = "profile")]
        Command::Profile {
            battle,
            window,
            top,
        } => report(profile::run(&battle, window, top)),
        Command::Map(command) => exit(maps::run(&command)),
        Command::Mission(command) => exit(missions::run(&command)),
    }
}

fn exit(ok: bool) -> ExitCode {
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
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
