use super::*;
use crate::core::ids::DestructibleId;
use crate::core::math::vec2;
use crate::map::MapSubject;
use crate::testing::{TestMap, group, river_crossing, shipped_content};

fn map() -> Map {
    let rows = ["....~~....", "....~~ff.."];
    Map::load(
        &TestMap::rows(&rows)
            .sectors(&["WWWWWWEEEE", "WWWWWWEEEE"])
            .entry("West", vec2(1.0, 1.0))
            .entry("East", vec2(19.0, 3.0))
            .building("Hut", crate::testing::rect(8, 0, 2, 1), 2)
            .build(),
    )
    .unwrap()
}

fn home() -> PerSide<Vec2> {
    PerSide {
        defender: vec2(1.0, 1.0),
        attacker: vec2(19.0, 3.0),
    }
}

fn territory() -> PerSide<Vec<String>> {
    PerSide {
        defender: vec!["Sector W".into()],
        attacker: vec!["Sector E".into()],
    }
}

fn error(setup: &MissionSetup) -> String {
    SetupError::Setup(setup.validate(&shipped_content(), &map()).unwrap_err()).to_string()
}

fn battle(squads: Vec<SquadGroup>) -> MissionSetup {
    MissionSetup::assault(squads, home(), territory())
}

fn prep() -> Prep {
    Prep {
        budget: 2000,
        deploy: vec!["Sector W".into()],
        units: vec!["rifle_squad".into(), "mg_team".into()],
        structures: vec!["sandbags".into()],
        defense: crate::setup::Defense::default(),
    }
}

/// One wave of one MG team from the east entry, assaulting the west.
fn attack() -> Attack {
    Attack {
        interval: 60.0,
        waves: vec![WaveDef {
            groups: vec![WaveGroupDef {
                unit: "mg_team".into(),
                count: 1,
                from: "East".into(),
                order: Some(SquadOrder::Assault { to: vec2(2.0, 2.0) }),
            }],
        }],
        doctrine: None,
    }
}

fn mission(prep: Prep) -> MissionSetup {
    MissionSetup {
        player: Side::Defender,
        home: home(),
        territory: territory(),
        attack: attack(),
        abilities: crate::setup::AbilitiesDef::default(),
        briefing: None,
        objective: None,
        score: None,
        start: Start::Prep(prep),
    }
}

#[test]
fn the_demo_scenario_parses_and_is_valid() {
    let setup = river_crossing();
    let content = shipped_content();
    let agents: u32 = setup
        .squads()
        .iter()
        .map(|g| g.count * content.unit(content.unit_id(&g.unit).unwrap()).squad_size)
        .sum();
    assert_eq!(agents, 3000);
    let map = Map::load(&crate::testing::river_town()).unwrap();
    let (mission, groups) = setup.validate(&content, &map).unwrap();
    assert_eq!(groups.len(), setup.squads().len());
    assert_eq!(
        mission.opens,
        Phase::Assault {
            since: crate::core::clock::Tick(0)
        }
    );
    assert_eq!(mission.budget, 0);
}

#[test]
fn the_shipped_mission_parses_and_is_valid() {
    let setup: MissionSetup =
        serde_json::from_str(include_str!("../../../../content/missions/river-town.json")).unwrap();
    let map = Map::load(&crate::testing::river_town()).unwrap();
    let (mission, groups) = setup.validate(&shipped_content(), &map).unwrap();
    assert_eq!(groups, []);
    assert_eq!(mission.opens, Phase::Prep);
    assert_eq!(mission.budget, 2000);
    assert_eq!(mission.deploy_sectors.len(), 5);
    assert_eq!(mission.units.len(), 4);
    assert_eq!(mission.structures.len(), 3);
    assert_eq!(mission.waves.len(), 4);
    assert_eq!(mission.interval.0, 90 * 20);
    assert_eq!(mission.starting.defender.len(), 5);
    assert_eq!(mission.starting.attacker.len(), 3);
    // The first wave: M6's attack, at 70% (it arrives from the entries, concentrated).
    let content = shipped_content();
    let first: u32 = mission.waves[0]
        .groups
        .iter()
        .map(|g| g.count * content.unit(g.unit).squad_size)
        .sum();
    assert_eq!(first, 294);
    // West of the river, not east of it.
    assert!(
        *mission
            .deploy
            .get(crate::core::grid::Cell { x: 100, y: 100 })
    );
    assert!(
        !mission
            .deploy
            .get(crate::core::grid::Cell { x: 260, y: 100 })
    );
}

#[test]
fn unknown_fields_are_rejected() {
    let json = include_str!("../../../../content/debug/river-crossing.json").replacen(
        "\"count\"",
        "\"number\"",
        1,
    );
    assert!(serde_json::from_str::<MissionSetup>(&json).is_err());
    let json = include_str!("../../../../content/missions/river-town.json").replacen(
        "\"budget\"",
        "\"money\"",
        1,
    );
    assert!(serde_json::from_str::<MissionSetup>(&json).is_err());
}

#[test]
fn the_order_defaults_to_hold() {
    let g: SquadGroup = serde_json::from_str(
        r#"{ "unit": "mg_team", "side": "defender", "at": { "x": 1, "y": 2 }, "count": 3 }"#,
    )
    .unwrap();
    assert_eq!(g.order, SquadOrder::Hold);
}

#[test]
fn errors_name_the_group_and_field() {
    let mut squads = vec![
        group("rifle_squad", vec2(1.0, 1.0), 1),
        group("tank", vec2(1.0, 1.0), 1),
    ];
    assert_eq!(
        error(&battle(squads.clone())),
        "setup.start.squads[1].unit: unknown unit \"tank\""
    );

    squads[1] = group("rifle_squad", vec2(1.0, 1.0), 0);
    assert_eq!(
        error(&battle(squads.clone())),
        "setup.start.squads[1].count: must be at least 1"
    );

    squads[1] = group("rifle_squad", vec2(25.0, 1.0), 1);
    assert_eq!(
        error(&battle(squads.clone())),
        "setup.start.squads[1].at: (25, 1) is outside the map"
    );

    squads[1] = group("light_armor", vec2(9.0, 1.0), 1);
    assert_eq!(
        error(&battle(squads.clone())),
        "setup.start.squads[1].at: Vehicle can't stand on water"
    );

    squads[1].at = vec2(1.0, 1.0);
    squads[1].order = SquadOrder::MoveTo {
        to: vec2(-1.0, 0.0),
    };
    assert_eq!(
        error(&battle(squads.clone())),
        "setup.start.squads[1].order.to: (-1, 0) is outside the map"
    );

    squads[1].order = SquadOrder::Garrison {
        building: DestructibleId(0),
    };
    assert_eq!(
        error(&battle(squads.clone())),
        "setup.start.squads[1].order.building: Light armor can't garrison"
    );
    squads[1].unit = "rifle_squad".into();
    squads[1].order = SquadOrder::Garrison {
        building: DestructibleId(3),
    };
    assert_eq!(
        error(&battle(squads.clone())),
        "setup.start.squads[1].order.building: no such building: 3"
    );

    squads[1].order = SquadOrder::HoldZone {
        zone: crate::zones::ZoneRef {
            index: 1,
            version: 1,
        },
    };
    assert_eq!(
        error(&battle(squads.clone())),
        "setup.start.squads[1].order: a setup has no zones to hold"
    );

    squads[1] = group("rifle_squad", vec2(1.0, 1.0), MAX_AGENTS);
    assert_eq!(
        error(&battle(squads)),
        "setup.start.squads: 200010 agents is more than the maximum of 20000"
    );
}

#[test]
fn homes_must_be_on_ground_everyone_can_enter() {
    let mut s = battle(vec![group("rifle_squad", vec2(1.0, 1.0), 1)]);
    assert!(s.validate(&shipped_content(), &map()).is_ok());
    s.home.attacker = vec2(13.0, 3.0);
    assert_eq!(
        error(&s),
        "setup.home.attacker: Vehicle can't stand on ford"
    );
    s.home.attacker = vec2(9.0, 1.0);
    assert_eq!(
        error(&s),
        "setup.home.attacker: On foot can't stand on water"
    );
    s.home.defender = vec2(-1.0, 1.0);
    assert_eq!(error(&s), "setup.home.defender: (-1, 1) is outside the map");
}

#[test]
fn every_sector_is_named_once() {
    let s = battle(vec![]);
    let (m, _) = s.validate(&shipped_content(), &map()).unwrap();
    assert_eq!(m.starting.defender, [crate::core::ids::SectorId(0)]);
    assert_eq!(m.starting.attacker, [crate::core::ids::SectorId(1)]);

    let mut s = battle(vec![]);
    s.territory.attacker.push("Sector W".into());
    assert_eq!(error(&s), "setup.territory: \"Sector W\" is named twice");
    let mut s = battle(vec![]);
    s.territory.attacker.clear();
    assert_eq!(error(&s), "setup.territory: \"Sector E\" has no holder");
    let mut s = battle(vec![]);
    s.territory.attacker.push("East town".into());
    assert_eq!(
        error(&s),
        "setup.territory.attacker[1]: no sector named \"East town\""
    );
}

#[test]
fn the_attack_is_checked() {
    let (m, _) = mission(prep())
        .validate(&shipped_content(), &map())
        .unwrap();
    assert_eq!(m.waves.len(), 1);
    assert_eq!(m.waves[0].groups[0].entry, 1);
    assert_eq!(m.interval.0, 1200);

    let check = |change: &dyn Fn(&mut Attack)| {
        let mut s = mission(prep());
        change(&mut s.attack);
        error(&s)
    };
    assert_eq!(
        check(&|a| a.interval = 5.0),
        "setup.attack.interval: must be between 10 and 1200, got 5"
    );
    assert_eq!(
        check(&|a| a.waves[0].groups[0].from = "Rail yard".into()),
        "setup.attack.waves[0].groups[0].from: no entry named \"Rail yard\""
    );
    assert_eq!(
        check(&|a| a.waves[0].groups[0].order = Some(SquadOrder::Hold)),
        "setup.attack.waves[0].groups[0].order: a wave needs moveTo or assault"
    );
    assert_eq!(
        check(&|a| a.waves[0].groups[0].order = None),
        "setup.attack.waves[0].groups[0].order: a wave needs moveTo or assault"
    );
    assert_eq!(
        check(&|a| a.waves[0].groups[0].unit = "tank".into()),
        "setup.attack.waves[0].groups[0].unit: unknown unit \"tank\""
    );
    assert_eq!(
        check(&|a| a.waves[0].groups[0].count = 0),
        "setup.attack.waves[0].groups[0].count: must be at least 1"
    );
    assert_eq!(
        check(&|a| a.waves[0].groups[0].count = 1000),
        "setup.attack.waves[0].groups[0].at: not enough room for 4000 agents within 200 m"
    );
    assert_eq!(
        check(&|a| a.waves = vec![a.waves[0].clone(); MAX_WAVES + 1]),
        "setup.attack.waves: at most 1000 waves, got 1001"
    );
    // A battle's placed squads count too.
    let mut s = battle(vec![group("rifle_squad", vec2(1.0, 1.0), 2000)]);
    s.attack = attack();
    assert_eq!(
        error(&s),
        "setup.attack: 20004 agents with the placed squads is more than the maximum of 20000"
    );
}

#[test]
fn the_attack_defaults_to_none() {
    let json = r#"{ "player": "defender",
        "home": { "defender": { "x": 1, "y": 1 }, "attacker": { "x": 19, "y": 3 } },
        "territory": { "defender": ["Sector W"], "attacker": ["Sector E"] },
        "start": { "kind": "assault", "squads": [] } }"#;
    let s: MissionSetup = serde_json::from_str(json).unwrap();
    assert_eq!(s.attack, Attack::default());
    let (m, _) = s.validate(&shipped_content(), &map()).unwrap();
    assert_eq!(m.waves, []);
}

#[test]
fn a_prep_mission_is_checked() {
    let (m, groups) = mission(prep())
        .validate(&shipped_content(), &map())
        .unwrap();
    assert_eq!(groups, []);
    assert_eq!(m.opens, Phase::Prep);
    assert!(m.can_deploy(crate::map::cell_rect(crate::testing::rect(0, 0, 6, 2))));
    assert!(!m.can_deploy(crate::map::cell_rect(crate::testing::rect(5, 0, 2, 1))));

    let mut p = prep();
    p.deploy = vec!["Sector W".into(), "Old Town".into()];
    assert_eq!(
        error(&mission(p)),
        "setup.start.deploy[1]: no sector named \"Old Town\""
    );
    let mut p = prep();
    p.deploy.clear();
    assert_eq!(
        error(&mission(p)),
        "setup.start.deploy: name at least one sector"
    );
    let mut p = prep();
    p.units.push("tank".into());
    assert_eq!(
        error(&mission(p)),
        "setup.start.units[2]: unknown unit \"tank\""
    );
    let mut p = prep();
    p.structures.push("wall".into());
    assert_eq!(
        error(&mission(p)),
        "setup.start.structures[1]: unknown structure \"wall\""
    );
    let mut p = prep();
    p.budget = 5_000_000;
    assert_eq!(
        error(&mission(p)),
        "setup.start.budget: must be at most 1000000, got 5000000"
    );
}

#[test]
fn map_errors_list_one_problem_per_line() {
    let err = SetupError::Map(vec![
        MapProblem::map("cellSize must be between 0.5 and 10, got 0".into()),
        MapProblem {
            subject: MapSubject::Entry("North road".into()),
            problem: "name is used twice".into(),
        },
    ]);
    assert_eq!(
        err.to_string(),
        "map: cellSize must be between 0.5 and 10, got 0\nentry \"North road\": name is used twice"
    );
}

#[test]
fn a_doctrine_gives_the_orders() {
    let mut s = mission(prep());
    s.attack.doctrine = Some("steamroller".into());
    s.attack.waves[0].groups[0].order = None;
    let (m, _) = s.validate(&shipped_content(), &map()).unwrap();
    let id = shipped_content().doctrine_id("steamroller").unwrap();
    assert_eq!(m.commander, crate::mission::CommanderKind::Doctrine(id));
    assert_eq!(m.waves[0].groups[0].order, SquadOrder::Hold);
    // Without a doctrine, nobody commands the waves.
    let (m, _) = mission(prep())
        .validate(&shipped_content(), &map())
        .unwrap();
    assert_eq!(m.commander, crate::mission::CommanderKind::Scripted);

    let check = |change: &dyn Fn(&mut MissionSetup)| {
        let mut s = mission(prep());
        s.attack.doctrine = Some("steamroller".into());
        s.attack.waves[0].groups[0].order = None;
        change(&mut s);
        error(&s)
    };
    assert_eq!(
        check(&|s| s.attack.doctrine = Some("steamroler".into())),
        "setup.attack.doctrine: no doctrine \"steamroler\""
    );
    assert_eq!(
        check(&|s| s.attack.waves[0].groups[0].order =
            Some(SquadOrder::Assault { to: vec2(2.0, 2.0) })),
        "setup.attack.waves[0].groups[0].order: the doctrine gives the orders"
    );
    assert_eq!(
        check(&|s| {
            s.territory.defender.push("Sector E".into());
            s.territory.attacker.clear();
        }),
        "setup.territory.attacker: a doctrine needs ground to stage on"
    );
}

#[test]
fn the_shipped_missions_validate() {
    let content = shipped_content();
    let map = Map::load(&crate::testing::river_town()).unwrap();
    for json in [
        include_str!("../../../../content/missions/river-town.json"),
        include_str!("../../../../content/debug/river-breach.json"),
        include_str!("../../../../content/debug/river-battle.json"),
        include_str!("../../../../content/debug/river-crossing.json"),
    ] {
        let setup: MissionSetup = serde_json::from_str(json).unwrap();
        setup.validate(&content, &map).unwrap();
    }
}

#[test]
fn the_shipped_missions_validate_and_only_river_town_has_abilities() {
    let content = shipped_content();
    let map = Map::load(&crate::testing::river_town()).unwrap();
    let town: MissionSetup =
        serde_json::from_str(include_str!("../../../../content/missions/river-town.json")).unwrap();
    let (mission, _) = town.validate(&content, &map).unwrap();
    let names = |side: Side| -> Vec<String> {
        mission
            .abilities
            .of(side)
            .uses
            .iter()
            .map(|&a| content.ability(a).id.clone())
            .collect()
    };
    assert_eq!(
        names(Side::Defender),
        ["artillery_barrage", "recon_drone", "air_strike"]
    );
    assert_eq!(names(Side::Attacker), ["artillery_barrage"]);
    assert_eq!(mission.abilities.defender.points.every.0, 15 * 20);
    let (debug, _) = river_crossing().validate(&content, &map).unwrap();
    for side in Side::BOTH {
        assert_eq!(debug.abilities.of(side).uses, []);
        assert_eq!(debug.abilities.of(side).points.max, 0);
    }
}
