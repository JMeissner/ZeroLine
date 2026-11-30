//! `harness battle`: one mission over many seeds, with an outcome table. The tuning loop for
//! matchups and River town, and the start of M11's `sweep`. A mission that starts in prep
//! plays its command log (the defense) until the assault starts; the outcome counts only
//! from there.
//!
//! The attacker is beaten only when it has no squad standing and no wave left to come;
//! otherwise the lull between waves would count as a defender's win.

use std::fmt::Write as _;
use std::ops::RangeInclusive;
use std::path::Path;

use sim::forces::Side;
use sim::mission::Waves;
use sim::orders::due;
use sim::{
    ContentDef, MapDef, MissionSetup, Phase, PresentationEvent, ScheduledCommand, Sim, View,
};

use crate::hash::{load_content, load_json};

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
pub fn fight(
    content: &ContentDef,
    map: &MapDef,
    setup: &MissionSetup,
    commands: &[ScheduledCommand],
    seed: u64,
    seconds: u32,
) -> std::result::Result<Result, Box<dyn std::error::Error>> {
    let mut sim = Sim::new(content, map, setup, seed)?;
    let mut waves = Vec::new();
    while sim.phase() == Phase::Prep {
        if sim.tick().0 >= PREP_LIMIT {
            return Err("the assault never started: the command log has no startAssault".into());
        }
        let out = sim.step(&due(commands, sim.tick().0));
        // The first wave arrives with the tick that starts the assault (counted in ).
        if out
            .events
            .iter()
            .any(|e| matches!(e, PresentationEvent::WaveArrived { .. }))
        {
            waves.push(0);
        }
    }
    let mut start = alive(&sim);
    let mut elapsed = 0;
    let mut peak_momentum: f32 = 0.0;
    let (mut routed, mut standing) = squads(&sim);
    let beaten = |sim: &Sim, standing: [usize; 2]| {
        standing[0] == 0 || (standing[1] == 0 && sim.waves() == Waves::Done)
    };
    // The first wave arrives with the assault's first tick.
    while elapsed < seconds && (elapsed == 0 || !beaten(&sim, standing)) {
        for _ in 0..TICKS_PER_SECOND {
            let out = sim.step(&due(commands, sim.tick().0));
            for e in &out.events {
                if let PresentationEvent::WaveArrived { wave } = e {
                    waves.push(elapsed);
                    start[1] += wave_soldiers(content, setup, usize::from(*wave));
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
    let territory = sim.territory();
    let sectors_lost = territory
        .controls()
        .iter()
        .enumerate()
        .filter(|(i, c)| {
            let id = sim::core::ids::SectorId(u16::try_from(*i).unwrap_or(u16::MAX));
            c.holder == Side::Attacker && territory.starting(id, Side::Defender)
        })
        .count();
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
    })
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
pub fn line(r: &Result) -> String {
    let what = match r.outcome {
        Outcome::Won(side) => format!("{} wins at {} s", side.name(), r.seconds),
        Outcome::Draw => format!("draw after {} s", r.seconds),
    };
    let waves: Vec<String> = r.waves.iter().map(ToString::to_string).collect();
    format!(
        "seed {}: {what} · left D {}/{} A {}/{} · routed D {} / A {} · sectors lost {} · waves at {} s · peak momentum {:.2}",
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
    )
}

/// The summary: `defender wins 41 · attacker wins 7 · draw 2 · mean 64 s · left D 23% / A 4%
/// · routed D 1 / A 9 · sectors lost 0.4 · waves 3.2 · peak momentum 0.21` (routed squads
/// at the end, sectors lost, waves arrived and the peak momentum: means per battle).
#[allow(clippy::cast_precision_loss)]
pub fn summary(results: &[Result]) -> String {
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
    let mut s = String::new();
    let _ = write!(
        s,
        "defender wins {} · attacker wins {} · draw {} · mean {mean:.0} s · left D {:.0}% / A {:.0}% · routed D {:.0} / A {:.0} · sectors lost {:.1} · waves {:.1} · peak momentum {:.2}",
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
    );
    s
}

/// `harness battle`: every seed, then the summary.
pub fn run(
    content: &Path,
    map: &Path,
    mission: &Path,
    commands: Option<&Path>,
    seeds: RangeInclusive<u64>,
    seconds: u32,
) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let content = load_content(content)?;
    let map: MapDef = load_json(map)?;
    let setup: MissionSetup = load_json(mission)?;
    let commands: Vec<ScheduledCommand> = commands.map(load_json).transpose()?.unwrap_or_default();
    let mut results = Vec::new();
    for seed in seeds {
        let r = fight(&content, &map, &setup, &commands, seed, seconds)?;
        println!("{}", line(&r));
        results.push(r);
    }
    println!("{}", summary(&results));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_are_a_number_or_an_inclusive_range() {
        assert_eq!(parse_seeds("7").unwrap(), 7..=7);
        assert_eq!(parse_seeds("1..50").unwrap(), 1..=50);
        assert!(parse_seeds("5..1").is_err());
        assert!(parse_seeds("x").is_err());
    }

    #[test]
    fn the_summary_counts_outcomes() {
        let r = |seed, outcome, left| Result {
            seed,
            outcome,
            seconds: 60,
            left,
            start: [10, 20],
            routed: [0, 3],
            sectors_lost: 1,
            waves: vec![0, 90],
            peak_momentum: 0.25,
        };
        let results = [
            r(1, Outcome::Won(Side::Defender), [5, 0]),
            r(2, Outcome::Won(Side::Attacker), [0, 10]),
            r(3, Outcome::Draw, [5, 10]),
        ];
        assert_eq!(
            summary(&results),
            "defender wins 1 · attacker wins 1 · draw 1 · mean 60 s · left D 33% / A 33% · routed D 0 / A 3 · sectors lost 1.0 · waves 2.0 · peak momentum 0.25"
        );
        assert_eq!(
            line(&results[0]),
            "seed 1: defender wins at 60 s · left D 5/10 A 0/20 · routed D 0 / A 3 · sectors lost 1 · waves at 0, 90 s · peak momentum 0.25"
        );
    }

    #[test]
    fn the_river_battle_runs() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let content = load_content(&root.join("content")).unwrap();
        let map: MapDef = load_json(&root.join("content/maps/river-town.json")).unwrap();
        let setup: MissionSetup = load_json(&root.join("content/debug/river-battle.json")).unwrap();
        let r = fight(&content, &map, &setup, &[], 1, 5).unwrap();
        assert_eq!(r.seconds, 5);
        assert_eq!(r.start, [74, 162]);
    }

    #[test]
    fn the_river_town_mission_plays_its_defense_first() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let content = load_content(&root.join("content")).unwrap();
        let map: MapDef = load_json(&root.join("content/maps/river-town.json")).unwrap();
        let setup: MissionSetup =
            load_json(&root.join("content/missions/river-town.json")).unwrap();
        let log: Vec<ScheduledCommand> =
            load_json(&root.join("content/missions/river-town.defense.json")).unwrap();
        let r = fight(&content, &map, &setup, &log, 1, 2).unwrap();
        assert_eq!(r.seconds, 2);
        // The defense, and the first wave (it arrives with the assault).
        assert!(r.start[0] > 100 && r.start[1] > 250, "{:?}", r.start);
        assert_eq!(r.waves, [0]);
        // Without a start, the battle can't begin.
        let err = fight(&content, &map, &setup, &[], 1, 2).unwrap_err();
        assert!(err.to_string().contains("startAssault"));
    }
}
