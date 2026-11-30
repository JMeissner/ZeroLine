//! Tests of `harness battle`.

use super::*;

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
        spent: [6, 3],
        strikes: [2, 1],
        decided: None,
        objective: false,
    };
    let map = river_town();
    let results = [
        r(1, Outcome::Won(Side::Defender), [5, 0]),
        r(2, Outcome::Won(Side::Attacker), [0, 10]),
        r(3, Outcome::Draw, [5, 10]),
    ];
    assert_eq!(
        summary(&map, &results),
        "defender wins 1 · attacker wins 1 · draw 1 · mean 60 s · left D 33% / A 33% · routed D 0 / A 3 · sectors lost 1.0 · waves 2.0 · peak momentum 0.25 · strikes D 2.0 / A 1.0 · rejected 0"
    );
    assert_eq!(
        line(&map, &results[0]),
        "seed 1: defender wins at 60 s · left D 5/10 A 0/20 · routed D 0 / A 3 · sectors lost 1 · waves at 0, 90 s · peak momentum 0.25 · CP D 6/2 · A 3/1 · M Old town 0s · A 40s · rejected 0"
    );
}

fn river_town() -> MapDef {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    load_json(&root.join("content/maps/river-town.json")).unwrap()
}

#[test]
fn a_mission_with_an_objective_ends_when_the_sim_decides() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let content = load_content(&root.join("content")).unwrap();
    let map = river_town();
    let setup: MissionSetup =
        load_json(&root.join("content/missions/river-town-bridges.json")).unwrap();
    let log: Vec<ScheduledCommand> =
        load_json(&root.join("content/missions/river-town-bridges.defense.json")).unwrap();
    // Too short to be decided.
    let r = fight(&content, &map, &setup, &log, 1, 3, Options::default()).unwrap();
    assert!(r.objective && r.decided.is_none());
    assert!(line(&map, &r).starts_with("seed 1: unresolved after 3 s"));
    assert!(summary(&map, &[r]).starts_with("won 0 · lost 0 · unresolved 1 · "));
    // Without a defense the force is gone at once.
    let r = fight(
        &content,
        &map,
        &setup,
        &[ScheduledCommand {
            tick: 0,
            command: sim::Command::new(sim::Order::StartAssault),
        }],
        1,
        3,
        Options::default(),
    )
    .unwrap();
    assert_eq!(r.seconds, 1);
    assert!(
        line(&map, &r).starts_with("seed 1: lost: force gone 0:00"),
        "{}",
        line(&map, &r)
    );
    assert!(summary(&map, &[r]).starts_with("won 0 · lost 1 (force gone 1) · unresolved 0 · "));
}

#[test]
fn the_river_battle_runs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let content = load_content(&root.join("content")).unwrap();
    let map: MapDef = load_json(&root.join("content/maps/river-town.json")).unwrap();
    let setup: MissionSetup = load_json(&root.join("content/debug/river-battle.json")).unwrap();
    let r = fight(&content, &map, &setup, &[], 1, 5, Options::default()).unwrap();
    assert_eq!(r.seconds, 5);
    assert_eq!(r.start, [74, 162]);
}

#[test]
fn the_river_town_mission_plays_its_defense_first() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let content = load_content(&root.join("content")).unwrap();
    let map = river_town();
    let setup: MissionSetup = load_json(&root.join("content/missions/river-town.json")).unwrap();
    let log: Vec<ScheduledCommand> =
        load_json(&root.join("content/missions/river-town.defense.json")).unwrap();
    let r = fight(&content, &map, &setup, &log, 1, 2, Options::default()).unwrap();
    assert_eq!(r.seconds, 2);
    // The defense, and the first wave (it arrives with the assault).
    assert!(r.start[0] > 100 && r.start[1] > 250, "{:?}", r.start);
    assert_eq!(r.waves, [0]);
    // The player's barrage goes to the first `Massing`'s staging point once it can pay.
    let respond = Respond {
        barrage: Some("artillery_barrage".into()),
        ..Respond::default()
    };
    let options = Options {
        respond: Some(&respond),
        explain: false,
    };
    let r = fight(&content, &map, &setup, &log, 1, 20, options).unwrap();
    assert_eq!((r.strikes[0], r.spent[0]), (1, 3), "{}", line(&map, &r));
    // Without a start, the battle can't begin.
    let err = fight(&content, &map, &setup, &[], 1, 2, Options::default()).unwrap_err();
    assert!(err.to_string().contains("startAssault"));
}
