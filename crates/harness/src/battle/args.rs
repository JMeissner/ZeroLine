//! What `harness battle` and `harness sweep` share: the arguments, loading them (with the
//! `--set` overrides and the `--defense`), and running every seed (in parallel threads:
//! each `Sim` is independent, and a seed's battle is the same on any thread).

use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;
use sim::forces::Side;
use sim::setup::{AssaultOrder, Defense, ObjectiveDef};
use sim::{Command, ContentDef, MapDef, MissionSetup, Order, ScheduledCommand, Start};

use crate::battle::{Options, Result, fight};
use crate::hash::load_json;
use crate::overrides::{self, Set};
use crate::respond::Respond;

/// When the harness starts the assault itself: after the 30 s of prep the logs use.
pub const START_TICK: u32 = 600;

#[derive(clap::Args, Clone, Debug)]
pub struct BattleArgs {
    /// The content directory (units, weapons, movement and combat JSON), e.g. content.
    #[arg(long)]
    pub content: PathBuf,
    /// Map JSON, for example content/maps/river-town.json. Left out, the mission's folder
    /// names it: content/missions/<map>/<id>.json plays content/maps/<map>.json.
    #[arg(long)]
    pub map: Option<PathBuf>,
    /// Mission JSON, for example content/debug/river-battle.json.
    #[arg(long)]
    pub mission: PathBuf,
    /// A command log applied on every seed, for example the defense a mission's prep
    /// buys (content/missions/river-town.defense.json).
    #[arg(long)]
    pub commands: Option<PathBuf>,
    /// A defense placed before the first tick, as the client's Load example defense places
    /// it, for example content/missions/river-town.example.json. Its `assault` commands are
    /// played too, each `at` seconds after the assault starts.
    #[arg(long)]
    pub defense: Option<PathBuf>,
    /// A defense that reads the enemy commander's reports: on each `Massing`, the
    /// reserve squads it names go to its zone for the named sector, for example
    /// content/missions/river-town.respond.json.
    #[arg(long)]
    pub respond: Option<PathBuf>,
    /// Print the candidates' scores whenever the commander picks a new target.
    #[arg(long)]
    pub explain: bool,
    /// After each battle, how the enemy commander fought: the doctrines it played and why,
    /// its reports by kind and its targets; then the same over every battle.
    #[arg(long)]
    pub ai: bool,
    /// Drop a side's abilities from the mission (`defender` or `attacker`; repeatable),
    /// to compare with and without.
    #[arg(long = "without-abilities", value_parser = crate::battle::parse_side)]
    pub without_abilities: Vec<Side>,
    /// A seed or an inclusive range, for example 1..50.
    #[arg(long, default_value = "1..20", value_parser = crate::battle::parse_seeds)]
    pub seeds: RangeInclusive<u64>,
    /// Game seconds of the assault before a battle counts as a draw (unresolved, with an
    /// objective). Default: the objective's seconds plus 10, or 300 without one.
    #[arg(long)]
    pub seconds: Option<u32>,
    /// Override a content or mission value (repeatable), for example
    /// `weapons.at_launcher.range=150`, `units.at_team.squadSize=4` or
    /// `mission.attack.waves.0.interval=90`. An array entry is found by its id.
    #[arg(long = "set", value_parser = Set::parse)]
    pub set: Vec<Set>,
    /// After the summary, print per unit, ability and structure what it did.
    #[arg(long)]
    pub ledger: bool,
}

/// Everything a battle reads besides the seed, loaded once.
pub struct Battle {
    pub content: ContentDef,
    pub map: MapDef,
    pub setup: MissionSetup,
    pub commands: Vec<ScheduledCommand>,
    pub respond: Option<Respond>,
    pub seconds: u32,
}

/// The files a battle reads, before `--set` (a sweep applies each value to them).
pub struct Files {
    content: BTreeMap<String, Value>,
    mission: Value,
    map: MapDef,
    commands: Vec<ScheduledCommand>,
    defense: Option<Defense>,
    respond: Option<Respond>,
}

impl BattleArgs {
    pub fn files(&self) -> std::result::Result<Files, String> {
        Ok(Files {
            content: overrides::content_values(&self.content)?,
            mission: load_json(&self.mission)?,
            map: load_json(&crate::missions::map_of(
                self.map.as_deref(),
                &self.mission,
                &self.content,
            )?)?,
            commands: self
                .commands
                .as_deref()
                .map(load_json)
                .transpose()?
                .unwrap_or_default(),
            defense: self.defense.as_deref().map(load_json).transpose()?,
            respond: self.respond.as_deref().map(load_json).transpose()?,
        })
    }

    /// The battle, with `--set` and then `extra` applied.
    pub fn battle(&self, files: &Files, extra: &[Set]) -> std::result::Result<Battle, String> {
        let sets: Vec<Set> = self.set.iter().chain(extra).cloned().collect();
        let (content, mut setup) = overrides::apply(&files.content, &files.mission, &sets)?;
        for side in &self.without_abilities {
            match side {
                Side::Defender => setup.abilities.defender = None,
                Side::Attacker => setup.abilities.attacker = None,
            }
        }
        if let Some(defense) = &files.defense {
            let Start::Prep(prep) = &mut setup.start else {
                return Err("--defense needs a mission that starts in prep".into());
            };
            prep.defense = defense.clone();
        }
        let seconds = self.seconds.unwrap_or(match &setup.objective {
            Some(
                ObjectiveDef::HoldTheLine { seconds, .. } | ObjectiveDef::Demolish { seconds, .. },
            ) => {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // ≤ 3,600
                let s = *seconds as u32;
                s + 10
            }
            None => 300,
        });
        let assault = files.defense.as_ref().map_or(&[][..], |d| &d.assault);
        Ok(Battle {
            commands: with_assault(with_start(&setup, &files.commands), assault),
            content,
            map: files.map.clone(),
            setup,
            respond: files.respond.clone(),
            seconds,
        })
    }
}

/// The log, with a `startAssault` at `START_TICK` if the mission starts in prep and the log
/// never starts the assault: a defense placed by `--defense`, or none at all.
pub fn with_start(setup: &MissionSetup, log: &[ScheduledCommand]) -> Vec<ScheduledCommand> {
    let mut log = log.to_vec();
    let starts = log
        .iter()
        .any(|c| matches!(c.command.order, Order::StartAssault));
    if matches!(setup.start, Start::Prep(_)) && !starts {
        log.push(ScheduledCommand {
            tick: START_TICK,
            command: Command::new(Order::StartAssault),
        });
        log.sort_by_key(|c| c.tick);
    }
    log
}

/// The log (which starts the assault) with a defense's `assault` commands, each `at` seconds
/// after the tick the assault starts in.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a battle's seconds
pub fn with_assault(
    mut log: Vec<ScheduledCommand>,
    assault: &[AssaultOrder],
) -> Vec<ScheduledCommand> {
    let start = log
        .iter()
        .find(|c| matches!(c.command.order, Order::StartAssault))
        .map_or(0, |c| c.tick);
    log.extend(assault.iter().map(|o| ScheduledCommand {
        // In the starting tick itself it's still prep.
        tick: start + ((o.at.max(0.0) * 20.0).round() as u32).max(1),
        command: o.command.clone(),
    }));
    log.sort_by_key(|c| c.tick);
    log
}

impl Battle {
    /// Every seed's battle, in seed order. With `explain` (which prints as it goes), one
    /// at a time; otherwise on every core.
    pub fn fight_all(
        &self,
        seeds: RangeInclusive<u64>,
        explain: bool,
    ) -> std::result::Result<Vec<Result>, String> {
        let seeds: Vec<u64> = seeds.collect();
        let options = Options {
            respond: self.respond.as_ref(),
            explain,
        };
        let one = |seed| {
            fight(
                &self.content,
                &self.map,
                &self.setup,
                &self.commands,
                seed,
                self.seconds,
                options,
            )
            .map_err(|e| format!("seed {seed}: {e}"))
        };
        if explain {
            return seeds.into_iter().map(one).collect();
        }
        let threads = std::thread::available_parallelism()
            .map_or(1, std::num::NonZero::get)
            .min(seeds.len().max(1));
        let next = AtomicUsize::new(0);
        let results: Mutex<Vec<Option<std::result::Result<Result, String>>>> =
            Mutex::new(vec![None; seeds.len()]);
        std::thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(|| {
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(&seed) = seeds.get(i) else { break };
                        let r = one(seed);
                        results.lock().expect("no thread panics holding it")[i] = Some(r);
                    }
                });
            }
        });
        results
            .into_inner()
            .expect("no thread panicked")
            .into_iter()
            .map(|r| r.expect("every seed ran"))
            .collect()
    }
}
