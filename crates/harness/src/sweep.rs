//! `harness sweep`: `battle` once per value of one `--vary <path>=<v1>,<v2>,…`, one summary
//! row per value: wins by tier, losses by reason, the median end time, and with `--watch
//! <unit id>` that unit's ledger line. The tuning loop is one command per question.

use std::fmt::Write as _;

use sim::forces::Side;

use crate::battle::ledger::{self, Ledger};
use crate::battle::{self, BattleArgs, Outcome, Result};
use crate::overrides::Set;

/// The values of `--vary`, one `Set` each.
#[derive(Clone, Debug)]
pub struct Vary(pub Vec<Set>);

/// `weapons.at_launcher.range=110,130,150`: one `Set` per value.
pub fn parse_vary(s: &str) -> std::result::Result<Vary, String> {
    let (path, values) = s
        .split_once('=')
        .ok_or_else(|| format!("--vary takes <path>=<v1>,<v2>,…, got {s}"))?;
    values
        .split(',')
        .map(|v| Set::parse(&format!("{path}={}", v.trim())))
        .collect::<std::result::Result<_, _>>()
        .map(Vary)
}

/// `harness sweep`: a row per value.
pub fn run(
    args: &BattleArgs,
    vary: &[Set],
    watch: Option<&str>,
) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let files = args.files()?;
    if let Some(first) = vary.first() {
        println!(
            "{} · seeds {}..{}",
            first.name(),
            args.seeds.start(),
            args.seeds.end()
        );
    }
    for set in vary {
        let battle = args.battle(&files, std::slice::from_ref(set))?;
        let results = battle.fight_all(args.seeds.clone(), false)?;
        let content =
            sim::content::Content::load(&battle.content).map_err(|e| format!("content: {e:?}"))?;
        println!(
            "{}",
            row(&set.shown(), &battle.map, &content, &results, watch)
        );
    }
    Ok(())
}

/// One value's row: `150: won 14 (Gold 2, Silver 5, Bronze 7) · lost 6 (West road 4, …) ·
/// median 600 s · AT team D: 40 squads, lost 31, kills 12 (1.1/100cp), hits 9 of 61`.
pub fn row(
    value: &str,
    map: &sim::MapDef,
    content: &sim::content::Content,
    results: &[Result],
    watch: Option<&str>,
) -> String {
    let mut s = format!("{value}: ");
    let objectives = battle::outcome_counts(map, results);
    if objectives.is_empty() {
        let wins = results
            .iter()
            .filter(|r| r.outcome == Outcome::Won(Side::Defender))
            .count();
        let _ = write!(s, "defender wins {wins}/{} · ", results.len());
    } else {
        s.push_str(&objectives);
    }
    let _ = write!(s, "median {} s", median(results));
    if let Some(id) = watch {
        let all = battle::total(results);
        for side in [Side::Defender, Side::Attacker] {
            if let Some(line) = watched(content, &all, side, id) {
                let _ = write!(s, " · {line}");
            }
        }
    }
    s
}

fn median(results: &[Result]) -> u32 {
    let mut seconds: Vec<u32> = results.iter().map(|r| r.seconds).collect();
    seconds.sort_unstable();
    seconds.get(seconds.len() / 2).copied().unwrap_or(0)
}

/// `AT team D: 40 squads, lost 31 of 120, broke 3, kills 12 (armor 5, 1.1/100cp), hits 9 of 61`.
fn watched(content: &sim::content::Content, all: &Ledger, side: Side, id: &str) -> Option<String> {
    let line = all.unit_line(content, side, id).filter(|l| l.squads > 0)?;
    let unit = content.units().find(|(_, u)| u.id == id)?.1;
    let letter = if side == Side::Defender { "D" } else { "A" };
    Some(format!(
        "{} {letter}: {} squads, lost {} of {}, broke {}, kills {} (armor {}, {}/100cp), hits {} of {}",
        unit.name,
        line.squads,
        line.lost,
        line.soldiers,
        line.broke,
        line.kills,
        line.armor,
        ledger::per_cost(side, &line, unit.cost),
        line.hits,
        line.shots
    ))
}
