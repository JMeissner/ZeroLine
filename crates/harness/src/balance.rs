//! The balance suite (plan M11.2, Decision 7): River town's targets, each a sweep over seeds
//! 1–20 to the mission's end. Minutes of battles, so the tests are ignored by `cargo test`;
//! `npm run test:balance` runs them (`cargo test --release -p harness -- --ignored`). As
//! with the matchups, the numbers state the intent: when one fails, tune `content/`, not
//! the test.

use std::path::{Path, PathBuf};

use sim::Start;
use sim::forces::Side;
use sim::objectives::{LossReason, Outcome};
use sim::setup::Defense;

use crate::battle::args::{Battle, BattleArgs};
use crate::battle::{Result, total};
use crate::hash::load_json;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn args(mission: &str) -> BattleArgs {
    BattleArgs {
        content: root().join("content"),
        map: Some(root().join("content/maps/river-town.json")),
        mission: root().join(mission),
        commands: None,
        defense: None,
        respond: None,
        explain: false,
        without_abilities: Vec::new(),
        seeds: 1..=20,
        seconds: None,
        set: Vec::new(),
        ledger: false,
        ai: false,
    }
}

const TOWN: &str = "content/missions/river-town.json";
const EXAMPLE: &str = "content/missions/river-town.example.json";
const RESPOND: &str = "content/missions/river-town.example.respond.json";

/// `mission` with the example defense, and the example's respond file if `respond`.
fn example(mission: &str, respond: bool) -> BattleArgs {
    let mut a = args(mission);
    a.defense = Some(root().join(EXAMPLE));
    if respond {
        a.respond = Some(root().join(RESPOND));
    }
    a
}

fn fight(a: &BattleArgs) -> (Battle, Vec<Result>) {
    let battle = a.battle(&a.files().unwrap(), &[]).unwrap();
    let results = battle.fight_all(a.seeds.clone(), false).unwrap();
    (battle, results)
}

fn wins(results: &[Result]) -> usize {
    results
        .iter()
        .filter(|r| {
            matches!(
                r.decided.as_ref().map(|d| d.outcome),
                Some(Outcome::Won { .. })
            )
        })
        .count()
}

/// The sectors named by the losses.
fn lost_sectors(results: &[Result]) -> Vec<u16> {
    let mut sectors: Vec<u16> = results
        .iter()
        .filter_map(|r| match r.decided.as_ref()?.outcome {
            Outcome::Lost {
                reason: LossReason::SectorLost { sector },
            } => Some(sector.0),
            _ => None,
        })
        .collect();
    sectors.sort_unstable();
    sectors.dedup();
    sectors
}

/// The best tier reached by a win.
fn best_tier(results: &[Result]) -> Option<sim::score::Tier> {
    results
        .iter()
        .filter_map(|r| r.decided.as_ref()?.card.as_ref().map(|c| c.tier))
        .max()
}

#[test]
#[ignore = "minutes of battles: npm run test:balance"]
fn doing_nothing_loses() {
    let (_, results) = fight(&args(TOWN));
    assert_eq!(wins(&results), 0);
}

#[test]
#[ignore = "minutes of battles: npm run test:balance"]
fn the_example_wins_and_the_respond_defense_does_better() {
    let (_, example_results) = fight(&example(TOWN, false));
    let (_, respond_results) = fight(&example(TOWN, true));
    assert!(
        wins(&example_results) >= 14,
        "example won {}",
        wins(&example_results)
    );
    assert!(
        wins(&respond_results) > wins(&example_results),
        "respond won {}, the example {}",
        wins(&respond_results),
        wins(&example_results)
    );
    assert!(
        best_tier(&respond_results) >= Some(sim::score::Tier::Gold),
        "{:?}",
        best_tier(&respond_results)
    );
}

#[test]
#[ignore = "minutes of battles: npm run test:balance"]
fn every_axis_is_defensible_and_the_losses_have_different_causes() {
    let mut sectors = lost_sectors(&fight(&example(TOWN, false)).1);
    for axis in ["north", "main", "forest"] {
        let (_, results) = fight(&example(
            &format!("content/debug/river-town-axis-{axis}.json"),
            true,
        ));
        assert!(wins(&results) >= 10, "{axis} axis won {}", wins(&results));
        sectors.extend(lost_sectors(&results));
    }
    sectors.sort_unstable();
    sectors.dedup();
    assert!(sectors.len() >= 2, "losses only ever name {sectors:?}");
}

#[test]
#[ignore = "minutes of battles: npm run test:balance"]
fn delay_demolish_is_winnable() {
    let mut a = args("content/missions/river-town-bridges.json");
    a.commands = Some(root().join("content/missions/river-town-bridges.defense.json"));
    a.respond = Some(root().join("content/missions/river-town-bridges.respond.json"));
    let (_, results) = fight(&a);
    assert!(wins(&results) >= 10, "won {}", wins(&results));
}

#[test]
#[ignore = "minutes of battles: npm run test:balance"]
fn no_defender_unit_is_useless_or_dominant() {
    let (battle, results) = fight(&example(TOWN, true));
    let content = sim::content::Content::load(&battle.content).unwrap();
    let ledger = total(&results);
    // Kills per 100 command points of each unit the defense buys.
    let mut rates: Vec<(String, f64)> = ledger.units[Side::Defender as usize]
        .iter()
        .enumerate()
        .filter(|(_, l)| l.squads > 0)
        .map(|(i, l)| {
            let unit = content.unit(sim::core::ids::UnitDefId(u16::try_from(i).unwrap()));
            let paid = f64::from(l.squads * unit.cost);
            (unit.name.clone(), f64::from(l.kills) * 100.0 / paid)
        })
        .collect();
    rates.sort_by(|a, b| a.1.total_cmp(&b.1));
    let median = rates[rates.len() / 2].1;
    for (name, rate) in &rates {
        assert!(
            *rate >= median / 2.0,
            "{name}: {rate:.1} kills/100 cp, median {median:.1}"
        );
    }
    // A defense of one unit at the example's cost doesn't beat the example.
    let (_, example_results) = fight(&example(TOWN, false));
    let defense: Defense = load_json(&root().join(EXAMPLE)).unwrap();
    // Not the AT gun: it can't hold a zone, and the defense's squads all do.
    for unit in ["rifle_squad", "mg_team", "at_team", "mortar_team"] {
        let a = example(TOWN, false);
        let mut battle = a.battle(&a.files().unwrap(), &[]).unwrap();
        let Start::Prep(prep) = &mut battle.setup.start else {
            panic!("River town starts in prep");
        };
        prep.defense = single(&defense, unit, prep.budget);
        let results = battle.fight_all(a.seeds.clone(), false).unwrap();
        assert!(
            wins(&results) < wins(&example_results),
            "only {unit}: won {}, the example {}",
            wins(&results),
            wins(&example_results)
        );
    }
}

/// `defense` with every squad made `unit`, structures dropped from the end until it fits
/// `budget`, then more of `unit` in the reserve zone with what's left.
fn single(defense: &Defense, unit: &str, budget: u32) -> Defense {
    let cost = |id: &str| match id {
        "rifle_squad" => 100,
        "mg_team" | "artillery_gun" => 120,
        "at_team" => 110,
        "mortar_team" => 130,
        "sandbags" => 20,
        "minefield" => 80,
        "drone_station" => 60,
        "air_control_post" => 150,
        _ => 40,
    };
    let mut d = defense.clone();
    for s in &mut d.squads {
        s.unit = unit.into();
    }
    let total = |d: &Defense| -> u32 {
        d.squads.iter().map(|s| cost(&s.unit)).sum::<u32>()
            + d.structures
                .iter()
                .map(|s| cost(s.structure()))
                .sum::<u32>()
    };
    while total(&d) > budget && d.structures.pop().is_some() {}
    while total(&d) + cost(unit) <= budget {
        d.squads.push(sim::setup::DefenseSquad {
            unit: unit.into(),
            to: sim::setup::DefensePlace::Zone { zone: 5 },
        });
    }
    d
}

#[test]
#[ignore = "minutes of battles: npm run test:balance"]
fn abilities_help_and_each_one_kills() {
    let (_, with) = fight(&example(TOWN, true));
    let mut a = example(TOWN, true);
    a.without_abilities = vec![Side::Defender];
    let (_, without) = fight(&a);
    assert!(
        wins(&with) >= wins(&without),
        "with {} without {}",
        wins(&with),
        wins(&without)
    );
    // A defense of abilities alone (no reserve moves) doesn't win more than reserves alone.
    let alone = |file: &str| {
        let mut a = example(TOWN, false);
        a.respond = Some(std::env::temp_dir().join(file));
        a
    };
    let respond: serde_json::Value = load_json(&root().join(RESPOND)).unwrap();
    let mut barrage = respond.clone();
    barrage["reserve"] = serde_json::json!([]);
    let mut reserves = respond.clone();
    reserves.as_object_mut().unwrap().remove("barrage");
    let mut air = respond.clone();
    air["barrage"] = "air_strike".into();
    let id = std::process::id();
    let files = [
        (format!("zeroline-barrage-{id}.json"), barrage),
        (format!("zeroline-reserves-{id}.json"), reserves),
        (format!("zeroline-air-{id}.json"), air),
    ];
    for (name, value) in &files {
        std::fs::write(std::env::temp_dir().join(name), value.to_string()).unwrap();
    }
    let (b1, abilities_only) = fight(&alone(&files[0].0));
    let (_, reserves_only) = fight(&alone(&files[1].0));
    let (b3, air_results) = fight(&alone(&files[2].0));
    for (name, _) in &files {
        std::fs::remove_file(std::env::temp_dir().join(name)).unwrap();
    }
    assert!(
        wins(&abilities_only) <= wins(&reserves_only),
        "abilities alone {} reserves alone {}",
        wins(&abilities_only),
        wins(&reserves_only)
    );
    // The barrage and the air strike each kill.
    for (battle, results, id) in [
        (&b1, &abilities_only, "artillery_barrage"),
        (&b3, &air_results, "air_strike"),
    ] {
        let index = battle
            .content
            .abilities
            .iter()
            .position(|a| a.id == id)
            .unwrap();
        let line = total(results).abilities[Side::Defender as usize][index];
        assert!(line.casts > 0 && line.kills > 0, "{id}: {line:?}");
    }
}
