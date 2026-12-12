//! Tests of `harness battle`.

use super::*;
use crate::battle::ledger::Ledger;
use sim::orders::due;

mod river_town;

#[test]
fn seeds_are_a_number_or_an_inclusive_range() {
    assert_eq!(parse_seeds("7").unwrap(), 7..=7);
    assert_eq!(parse_seeds("1..50").unwrap(), 1..=50);
    assert!(parse_seeds("5..1").is_err());
    assert!(parse_seeds("x").is_err());
}

#[test]
fn sides_parse_by_name() {
    assert_eq!(parse_side("attacker"), Ok(Side::Attacker));
    assert!(parse_side("both").is_err());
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
        timeline: "M Old town 0s · A 40s".into(),
        rejected: 0,
        supplies: [
            SuppliesLine {
                left: 340,
                earned: 820,
                spent: 760,
            },
            SuppliesLine::default(),
        ],
        strikes: [2, 1],
        decided: None,
        objective: false,
        ledger: Ledger::default(),
        reports: Vec::new(),
        played: Vec::new(),
    };
    let map = river_town();
    let results = [
        r(1, Outcome::Won(Side::Defender), [5, 0]),
        r(2, Outcome::Won(Side::Attacker), [0, 10]),
        r(3, Outcome::Draw, [5, 10]),
    ];
    assert_eq!(
        summary(&map, &results),
        "defender wins 1 · attacker wins 1 · draw 1 · mean 60 s · left D 33% / A 33% · routed D 0 / A 3 · sectors lost 1.0 · waves 2.0 · peak momentum 0.25 · strikes D 2.0 / A 1.0 · rejected 0 · Supplies D +820 −760 / A +0 −0"
    );
    assert_eq!(
        line(&map, &results[0]),
        "seed 1: defender wins at 60 s · left D 5/10 A 0/20 · routed D 0 / A 3 · sectors lost 1 · waves at 0, 90 s · peak momentum 0.25 · strikes D 2 / A 1 · M Old town 0s · A 40s · rejected 0 · S D 340 +820 −760 · A 0 +0 −0"
    );
}

#[test]
fn a_defenses_assault_commands_come_after_the_assault_starts() {
    use crate::battle::args::{START_TICK, with_assault};
    let defense: sim::setup::Defense = serde_json::from_str(
        r#"{ "assault": [
            { "at": 120, "command": { "player": 0, "order": { "kind": "recruit", "unit": 0,
              "to": { "kind": "point", "at": { "x": 1, "y": 2 } } } } },
            { "at": 0, "command": { "player": 0, "order": { "kind": "blow", "bridge": 0 } } }
        ] }"#,
    )
    .unwrap();
    assert!(defense.is_empty(), "it places nothing before the assault");
    let log = vec![ScheduledCommand {
        tick: START_TICK,
        command: sim::Command::new(sim::Order::StartAssault),
    }];
    let ticks: Vec<u32> = with_assault(log, &defense.assault)
        .iter()
        .map(|c| c.tick)
        .collect();
    assert_eq!(ticks, [START_TICK, START_TICK + 1, START_TICK + 2400]);
}

fn river_town() -> MapDef {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    load_json(&root.join("content/maps/river-town.json")).unwrap()
}
