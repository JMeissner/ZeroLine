//! `harness battle`: one mission over many seeds, with an outcome table. The tuning loop for
//! matchups and River town, and the start of M11's `sweep`. A mission that starts in prep
//! plays its command log (the defense) until the assault starts; the outcome counts only
//! from there.
//!
//! The attacker is beaten only when it has no squad standing and no wave left to come;
//! otherwise the lull between waves would count as a defender's win.
//!
//! A mission with an objective ends when the sim resolves it (plan M10): the line and the
//! summary print the sim's outcome, its reason, the tier and the breach. Without one, the
//! harness's own rule above decides.
//!
//! Each line ends with the enemy commander's reports as a timeline and the count of its
//! rejected commands (none expected). `--respond` plays a defense that reads the reports
//! (`respond.rs`); `--explain` prints the scores of every candidate whenever the commander
//! picks a new target.

use std::fmt::Write as _;
use std::ops::RangeInclusive;
use std::path::Path;

use sim::ai::Report;
use sim::forces::Side;
use sim::mission::Waves;
use sim::orders::due;
use sim::{
    ContentDef, MapDef, MissionSetup, Phase, PresentationEvent, ScheduledCommand, Sim, View,
};

use crate::hash::{load_content, load_json};
use crate::respond::{Respond, timeline};

const TICKS_PER_SECOND: u32 = 20;
/// The longest prep a battle waits through for the log's `startAssault`, in ticks.
const PREP_LIMIT: u32 = 20 * 60 * 10;

/// How one battle ended. A side loses when it has no soldiers left, or only routed squads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Won(Side),
    /// Both sides still stand when the time is up (or both fell together).
    Draw,
}

#[derive(Clone, Debug)]
pub struct Result {
    pub seed: u64,
    pub outcome: Outcome,
    /// Game seconds of the assault until the end (or the time limit).
    pub seconds: u32,
    /// Soldiers left, and in all (at the start, and in the waves that arrived), per side
    /// (defender, attacker).
    pub left: [usize; 2],
    pub start: [usize; 2],
    /// Squads routed at the end, per side.
    pub routed: [usize; 2],
    /// The defender's starting sectors the attacker holds at the end.
    pub sectors_lost: usize,
    /// Game seconds of the assault at which each wave arrived.
    pub waves: Vec<u32>,
    /// The highest momentum, 0–1.
    pub peak_momentum: f32,
    /// The commander's reports, as a timeline (`respond::timeline`).
    pub timeline: String,
    /// The commander's commands `orders` rejected.
    pub rejected: usize,
    /// Per side (defender, attacker): command points spent, and strikes called.
    pub spent: [u32; 2],
    pub strikes: [u32; 2],
    /// The sim's result, for a mission with an objective that was decided in time.
    pub decided: Option<sim::mission::MissionResult>,
    /// Whether the mission has an objective (it's unresolved when `result` is none).
    pub objective: bool,
}

/// What a battle does besides playing its command log.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options<'a> {
    /// A defense that reads the reports.
    pub respond: Option<&'a Respond>,
    /// Print the candidates' scores when the commander picks a new target.
    pub explain: bool,
}

/// Parses `"defender"` or `"attacker"`.
pub fn parse_side(s: &str) -> std::result::Result<Side, String> {
    match s {
        "defender" => Ok(Side::Defender),
        "attacker" => Ok(Side::Attacker),
        _ => Err(format!("a side is defender or attacker, got {s}")),
    }
}

/// Parses `"3"` or `"1..50"` (inclusive).
pub fn parse_seeds(s: &str) -> std::result::Result<RangeInclusive<u64>, String> {
    let bad = |_| format!("seeds must be a number or a range like 1..50, got {s}");
    let Some((a, b)) = s.split_once("..") else {
        let n = s.parse().map_err(bad)?;
        return Ok(n..=n);
    };
    let (a, b) = (a.parse().map_err(bad)?, b.parse().map_err(bad)?);
    if a > b {
        return Err(format!("the range {s} is empty"));
    }
    Ok(a..=b)
}

fn alive(sim: &Sim) -> [usize; 2] {
    let mut left = [0; 2];
    for a in sim.snapshot(View::All).agents() {
        left[usize::from(a.side.min(1))] += 1;
    }
    left
}

/// Per side: squads that are routed, and squads that aren't.
fn squads(sim: &Sim) -> ([usize; 2], [usize; 2]) {
    let (mut routed, mut standing) = ([0; 2], [0; 2]);
    for (_, s) in sim.forces().squads.iter() {
        let side = s.side as usize;
        if s.state.routed() {
            routed[side] += 1;
        } else {
            standing[side] += 1;
        }
    }
    (routed, standing)
}

/// Runs one battle: through prep (playing `commands`) until the assault starts, then until
/// a side has no squad standing (none left, or all routed) or `seconds` pass. `commands`
/// keep being applied in the assault.
#[allow(clippy::too_many_lines)] // the battle loop and what it tallies, in one place
pub fn fight(
    content: &ContentDef,
    map: &MapDef,
    setup: &MissionSetup,
    commands: &[ScheduledCommand],
    seed: u64,
    seconds: u32,
    options: Options<'_>,
) -> std::result::Result<Result, Box<dyn std::error::Error>> {
    let mut sim = Sim::new(content, map, setup, seed)?;
    let mut waves = prep(&mut sim, commands)?;
    let mut start = alive(&sim);
    let mut elapsed = 0;
    let mut peak_momentum: f32 = 0.0;
    let (mut routed, mut standing) = squads(&sim);
    let objective = sim.mission().objective.is_some();
    // With an objective, the sim decides; otherwise a side with no squad standing loses.
    let beaten = |sim: &Sim, standing: [usize; 2]| {
        if objective {
            sim.phase().resolved()
        } else {
            standing[0] == 0 || (standing[1] == 0 && sim.waves() == Waves::Done)
        }
    };
    let mut reports: Vec<(u32, Report)> = Vec::new();
    let mut rejected = 0;
    let mut answers = Vec::new();
    let mut target = None;
    // A `Massing`'s staging point the barrage is still to go to.
    let mut shell: Option<sim::core::math::Vec2> = None;
    let (mut spent, mut strikes) = ([0u32; 2], [0u32; 2]);
    // The first wave arrives with the assault's first tick.
    while elapsed < seconds && (elapsed == 0 || !beaten(&sim, standing)) {
        for _ in 0..TICKS_PER_SECOND {
            let scores = options.explain.then(|| sim.explain());
            if sim.phase().resolved() {
                break;
            }
            let mut now = due(commands, sim.tick().0);
            now.append(&mut answers);
            if let Some(r) = options.respond {
                now.extend(r.blow(&sim));
            }
            if let (Some(at), Some(r)) = (shell, options.respond)
                && let Some(cast) = r.shell(&sim, at)
            {
                now.push(cast);
                shell = None;
            }
            let out = sim.step(&now);
            for e in &out.events {
                match e {
                    PresentationEvent::WaveArrived { wave } => {
                        waves.push(elapsed);
                        start[1] += wave_soldiers(content, setup, usize::from(*wave));
                    }
                    PresentationEvent::Intel { report } => {
                        reports.push((elapsed, *report));
                        if let Some(r) = options.respond {
                            answers.extend(r.answer(&sim, report));
                        }
                        if let Report::Massing { at, .. } = report {
                            shell = Some(*at);
                        }
                        if let Report::Massing { sector, .. } = report {
                            if let Some(scores) = &scores
                                && target != Some(*sector)
                            {
                                println!("{}", explain(&sim, seed, elapsed, scores));
                            }
                            target = Some(*sector);
                        }
                    }
                    PresentationEvent::StrikeCalled { side, ability, .. } => {
                        let id = sim::core::ids::AbilityDefId(*ability);
                        strikes[*side as usize] += 1;
                        spent[*side as usize] += sim.content().ability(id).cost;
                    }
                    PresentationEvent::CommandRejected { reason, command } => {
                        eprintln!(
                            "seed {seed}, {elapsed} s: command rejected: {reason}: {command:?}"
                        );
                    }
                    PresentationEvent::CommanderRejected { reason, command } => {
                        rejected += 1;
                        eprintln!(
                            "seed {seed}, {elapsed} s: commander rejected: {reason}: {command:?}"
                        );
                    }
                    _ => {}
                }
            }
            peak_momentum = peak_momentum.max(sim.territory().momentum());
        }
        elapsed += 1;
        (routed, standing) = squads(&sim);
    }
    let outcome = match standing {
        [0, a] if a > 0 => Outcome::Won(Side::Attacker),
        [d, 0] if d > 0 && sim.waves() == Waves::Done => Outcome::Won(Side::Defender),
        _ => Outcome::Draw,
    };
    let sectors_lost = sectors_lost(&sim);
    Ok(Result {
        seed,
        outcome,
        seconds: elapsed,
        left: alive(&sim),
        start,
        routed,
        sectors_lost,
        waves,
        peak_momentum,
        timeline: timeline(&sim, &reports),
        rejected,
        spent,
        strikes,
        decided: sim.result(),
        objective,
    })
}

/// The defender's starting sectors the attacker holds.
fn sectors_lost(sim: &Sim) -> usize {
    let territory = sim.territory();
    territory
        .controls()
        .iter()
        .enumerate()
        .filter(|(i, c)| {
            let id = sim::core::ids::SectorId(u16::try_from(*i).unwrap_or(u16::MAX));
            c.holder == Side::Attacker && territory.starting(id, Side::Defender)
        })
        .count()
}

/// Plays `commands` through prep until the assault starts. Returns `[0]` when the first wave
/// arrived with the tick that started it.
fn prep(
    sim: &mut Sim,
    commands: &[ScheduledCommand],
) -> std::result::Result<Vec<u32>, Box<dyn std::error::Error>> {
    let mut waves = Vec::new();
    while sim.phase() == Phase::Prep {
        if sim.tick().0 >= PREP_LIMIT {
            return Err("the assault never started: the command log has no startAssault".into());
        }
        let out = sim.step(&due(commands, sim.tick().0));
        if out
            .events
            .iter()
            .any(|e| matches!(e, PresentationEvent::WaveArrived { .. }))
        {
            waves.push(0);
        }
    }
    Ok(waves)
}

/// The candidates' scores, best first: `seed 3 · 12 s: Old town 1.42 (weakness 1.00 depth
/// 0.88 reach 0.75 persistence 0.00) · …`.
fn explain(sim: &Sim, seed: u64, elapsed: u32, scores: &[sim::ai::scoring::Scores]) -> String {
    let mut ranked = scores.to_vec();
    ranked.sort_by(|a, b| b.total.total_cmp(&a.total));
    let parts: Vec<String> = ranked
        .iter()
        .map(|s| {
            format!(
                "{} {:.2} (weakness {:.2} depth {:.2} reach {:.2} persistence {:.2})",
                sim.map().sectors.get(s.sector).name,
                s.total,
                s.weakness,
                s.depth,
                s.reach,
                s.persistence
            )
        })
        .collect();
    format!("seed {seed} · {elapsed} s: {}", parts.join(" · "))
}

/// The soldiers in wave `i` of the setup's attack.
fn wave_soldiers(content: &ContentDef, setup: &MissionSetup, i: usize) -> usize {
    setup.attack.waves.get(i).map_or(0, |wave| {
        wave.groups
            .iter()
            .map(|g| {
                let size = content
                    .units
                    .iter()
                    .find(|u| u.id == g.unit)
                    .map_or(0, |u| u.squad_size);
                (g.count * size) as usize
            })
            .sum()
    })
}

/// One line per battle.
pub fn line(map: &MapDef, r: &Result) -> String {
    let what = match (&r.decided, r.objective, r.outcome) {
        (Some(result), _, _) => outcome::decided(map, result),
        (None, true, _) => format!("unresolved after {} s", r.seconds),
        (None, false, Outcome::Won(side)) => format!("{} wins at {} s", side.name(), r.seconds),
        (None, false, Outcome::Draw) => format!("draw after {} s", r.seconds),
    };
    let waves: Vec<String> = r.waves.iter().map(ToString::to_string).collect();
    format!(
        "seed {}: {what} · left D {}/{} A {}/{} · routed D {} / A {} · sectors lost {} · waves at {} s · peak momentum {:.2} · CP D {}/{} · A {}/{} · {} · rejected {}",
        r.seed,
        r.left[0],
        r.start[0],
        r.left[1],
        r.start[1],
        r.routed[0],
        r.routed[1],
        r.sectors_lost,
        if waves.is_empty() {
            "-".to_owned()
        } else {
            waves.join(", ")
        },
        r.peak_momentum,
        r.spent[0],
        r.strikes[0],
        r.spent[1],
        r.strikes[1],
        r.timeline,
        r.rejected,
    )
}

/// The summary: `defender wins 41 · attacker wins 7 · draw 2 · mean 64 s · left D 23% / A 4%
/// · routed D 1 / A 9 · sectors lost 0.4 · waves 3.2 · peak momentum 0.21` (routed squads
/// at the end, sectors lost, waves arrived and the peak momentum: means per battle).
#[allow(clippy::cast_precision_loss)]
pub fn summary(map: &MapDef, results: &[Result]) -> String {
    let count = |o: Outcome| results.iter().filter(|r| r.outcome == o).count();
    let n = results.len().max(1) as f64;
    let mean = results.iter().map(|r| f64::from(r.seconds)).sum::<f64>() / n;
    let share = |i: usize| {
        results
            .iter()
            .map(|r| r.left[i] as f64 / r.start[i].max(1) as f64)
            .sum::<f64>()
            / n
            * 100.0
    };
    let routed = |i: usize| results.iter().map(|r| r.routed[i] as f64).sum::<f64>() / n;
    let mean_of = |f: &dyn Fn(&Result) -> f64| results.iter().map(f).sum::<f64>() / n;
    let mut s = outcome::objectives(map, results);
    let _ = write!(
        s,
        "defender wins {} · attacker wins {} · draw {} · mean {mean:.0} s · left D {:.0}% / A {:.0}% · routed D {:.0} / A {:.0} · sectors lost {:.1} · waves {:.1} · peak momentum {:.2} · strikes D {:.1} / A {:.1} · rejected {}",
        count(Outcome::Won(Side::Defender)),
        count(Outcome::Won(Side::Attacker)),
        count(Outcome::Draw),
        share(0),
        share(1),
        routed(0),
        routed(1),
        mean_of(&|r| r.sectors_lost as f64),
        mean_of(&|r| r.waves.len() as f64),
        mean_of(&|r| f64::from(r.peak_momentum)),
        mean_of(&|r| f64::from(r.strikes[0])),
        mean_of(&|r| f64::from(r.strikes[1])),
        results.iter().map(|r| r.rejected).sum::<usize>(),
    );
    s
}

/// `harness battle`: every seed, then the summary.
#[allow(clippy::too_many_arguments)] // the command line, spelled out
pub fn run(
    content: &Path,
    map: &Path,
    mission: &Path,
    commands: Option<&Path>,
    respond: Option<&Path>,
    explain: bool,
    without: &[Side],
    seeds: RangeInclusive<u64>,
    seconds: Option<u32>,
) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let content = load_content(content)?;
    let map: MapDef = load_json(map)?;
    let mut setup: MissionSetup = load_json(mission)?;
    for side in without {
        match side {
            Side::Defender => setup.abilities.defender = None,
            Side::Attacker => setup.abilities.attacker = None,
        }
    }
    // Default: the objective's clock and 10 s more, or 300 s without one.
    let seconds = match (seconds, &setup.objective) {
        (Some(s), _) => s,
        (
            None,
            Some(
                sim::setup::ObjectiveDef::HoldTheLine { seconds, .. }
                | sim::setup::ObjectiveDef::Demolish { seconds, .. },
            ),
        ) => {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // ≤ 3,600
            let s = *seconds as u32;
            s + 10
        }
        (None, None) => 300,
    };
    let commands: Vec<ScheduledCommand> = commands.map(load_json).transpose()?.unwrap_or_default();
    let respond: Option<Respond> = respond.map(load_json).transpose()?;
    let options = Options {
        respond: respond.as_ref(),
        explain,
    };
    let mut results = Vec::new();
    for seed in seeds {
        let r = fight(&content, &map, &setup, &commands, seed, seconds, options)?;
        println!("{}", line(&map, &r));
        results.push(r);
    }
    println!("{}", summary(&map, &results));
    Ok(())
}

mod outcome;
#[cfg(test)]
mod tests;
