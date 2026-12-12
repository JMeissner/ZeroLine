//! `harness battle` on the shipped River town missions: the outcomes, counts and logs depend
//! on the map's ground and the missions' placements. Run with `npm run test:river`;
//! `test:fast` skips them.

use super::*;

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
    // The player's barrage goes to the first `Massing`'s staging point. Its gun casts it, so
    // it costs no command points.
    let respond = Respond {
        barrage: Some("artillery_barrage".into()),
        ..Respond::default()
    };
    let options = Options {
        respond: Some(&respond),
        explain: false,
    };
    let r = fight(&content, &map, &setup, &log, 1, 20, options).unwrap();
    assert_eq!((r.strikes[0], r.spent[0]), (1, 0), "{}", line(&map, &r));
    // Without a start, the battle can't begin.
    let err = fight(&content, &map, &setup, &[], 1, 2, Options::default()).unwrap_err();
    assert!(err.to_string().contains("startAssault"));
}

fn args(mission: &str) -> BattleArgs {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    BattleArgs {
        content: root.join("content"),
        map: Some(root.join("content/maps/river-town.json")),
        mission: root.join(mission),
        commands: None,
        defense: None,
        respond: None,
        explain: false,
        without_abilities: Vec::new(),
        seeds: 1..=1,
        seconds: None,
        set: Vec::new(),
        ledger: false,
        ai: false,
    }
}

/// The `Defense` the sim reports when the assault starts.
fn reported(setup: &MissionSetup, log: &[ScheduledCommand]) -> sim::setup::Defense {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let content = load_content(&root.join("content")).unwrap();
    let mut sim = Sim::new(&content, &river_town(), setup, 1).unwrap();
    loop {
        let out = sim.step(&due(log, sim.tick().0));
        for e in out.events {
            if let PresentationEvent::Defense { defense } = e {
                return defense;
            }
        }
        assert!(sim.tick().0 < 2_000, "the assault never started");
    }
}

#[test]
fn the_harness_starts_a_prep_mission_that_never_starts() {
    let a = args("content/missions/river-town.json");
    let battle = a.battle(&a.files().unwrap(), &[]).unwrap();
    assert_eq!(battle.commands.len(), 1);
    assert_eq!(battle.commands[0].tick, args::START_TICK);
    assert_eq!(battle.seconds, 610);
    let r = fight(
        &battle.content,
        &battle.map,
        &battle.setup,
        &battle.commands,
        1,
        2,
        Options::default(),
    )
    .unwrap();
    assert_eq!(r.start[0], 0, "no defense");
    // A log that starts the assault is left as it is.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let log: Vec<ScheduledCommand> =
        load_json(&root.join("content/missions/river-town.defense.json")).unwrap();
    assert_eq!(args::with_start(&battle.setup, &log).len(), log.len());
}

#[test]
fn a_defense_is_placed_as_the_client_places_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let setup: MissionSetup = load_json(&root.join("content/missions/river-town.json")).unwrap();
    let log: Vec<ScheduledCommand> =
        load_json(&root.join("content/missions/river-town.defense.json")).unwrap();
    // The defense the log buys, as the client keeps it.
    let defense = reported(&setup, &log);
    assert!(defense.squads.len() > 5, "{defense:?}");
    let file = std::env::temp_dir().join(format!("zeroline-defense-{}.json", std::process::id()));
    std::fs::write(&file, serde_json::to_string(&defense).unwrap()).unwrap();
    let mut a = args("content/missions/river-town.json");
    a.defense = Some(file.clone());
    let battle = a.battle(&a.files().unwrap(), &[]);
    std::fs::remove_file(&file).unwrap();
    let battle = battle.unwrap();
    // Placed by `--defense` and started by the harness, it's the same defense.
    assert_eq!(reported(&battle.setup, &battle.commands), defense);
}

#[test]
fn the_ledger_adds_up_to_the_soldiers_in_the_summary() {
    let mut a = args("content/missions/river-town.json");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    a.commands = Some(root.join("content/missions/river-town.defense.json"));
    a.seconds = Some(150);
    let battle = a.battle(&a.files().unwrap(), &[]).unwrap();
    let respond = Respond {
        barrage: Some("artillery_barrage".into()),
        ..Respond::default()
    };
    let options = Options {
        respond: Some(&respond),
        explain: false,
    };
    let r = fight(
        &battle.content,
        &battle.map,
        &battle.setup,
        &battle.commands,
        1,
        150,
        options,
    )
    .unwrap();
    let l = &r.ledger;
    let mut kills = l.demolition_kills[0] + l.demolition_kills[1];
    for side in 0..2 {
        let units = &l.units[side];
        let soldiers: u32 = units.iter().map(|u| u.soldiers).sum();
        let lost: u32 = units.iter().map(|u| u.lost).sum();
        assert_eq!(soldiers as usize, r.start[side], "side {side}");
        assert_eq!(lost as usize, r.start[side] - r.left[side], "side {side}");
        kills += units.iter().map(|u| u.kills).sum::<u32>();
        kills += l.abilities[side].iter().map(|a| a.kills).sum::<u32>();
        kills += l.structures[side].iter().map(|s| s.kills).sum::<u32>();
    }
    // Every death is credited once.
    let lost = u32::try_from(r.start[0] - r.left[0] + r.start[1] - r.left[1]).unwrap();
    assert!(lost > 0);
    assert_eq!(kills, lost);
    let barrage = battle
        .content
        .abilities
        .iter()
        .position(|x| x.id == "artillery_barrage")
        .unwrap();
    assert!(l.abilities[0][barrage].casts >= 1);
    let table = ledger::table(
        &sim::content::Content::load(&battle.content).unwrap(),
        &total(&[r]),
    );
    assert!(table.starts_with("unit "), "{table}");
    assert!(table.contains("AT team"), "{table}");
}

#[test]
fn each_forced_axis_mission_is_river_town_from_one_entry() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let town: serde_json::Value =
        load_json(&root.join("content/missions/river-town.json")).unwrap();
    for (axis, entry) in [
        ("north", "North road"),
        ("main", "Main road"),
        ("forest", "Forest track"),
    ] {
        let mut want = town.clone();
        want["briefing"]["name"] = format!("Hold the line ({axis} axis, debug)").into();
        for wave in want["attack"]["waves"].as_array_mut().unwrap() {
            for group in wave["groups"].as_array_mut().unwrap() {
                group["from"] = entry.into();
            }
        }
        let path = format!("content/debug/river-town-axis-{axis}.json");
        let got: serde_json::Value = load_json(&root.join(&path)).unwrap();
        assert_eq!(got, want, "{path}: regenerate it from river-town.json");
    }
}
