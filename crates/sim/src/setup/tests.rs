use super::*;
use crate::core::ids::DestructibleId;
use crate::core::math::vec2;
use crate::map::MapSubject;
use crate::testing::{TestMap, group, shipped_content};

mod river_town;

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
        limits: std::collections::BTreeMap::new(),
        defense: crate::setup::Defense::default(),
    }
}

/// One wave of one MG team from the east entry, assaulting the west.
fn attack() -> Attack {
    Attack {
        interval: 60.0,
        phases: Vec::new(),
        generate: None,
        waves: vec![WaveDef {
            groups: vec![WaveGroupDef {
                unit: "mg_team".into(),
                count: 1,
                from: "East".into(),
                or: Vec::new(),
                order: Some(SquadOrder::Assault { to: vec2(2.0, 2.0) }),
            }],
        }],
        doctrine: None,
        fronts: Vec::new(),
    }
}

fn mission(prep: Prep) -> MissionSetup {
    MissionSetup {
        player: Side::Defender,
        home: home(),
        territory: territory(),
        attack: attack(),
        abilities: crate::setup::AbilitiesDef::default(),
        command_post: None,
        supplies: SuppliesDef::default(),
        briefing: None,
        objective: None,
        score: None,
        start: Start::Prep(prep),
    }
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
        group("hovercraft", vec2(1.0, 1.0), 1),
    ];
    assert_eq!(
        error(&battle(squads.clone())),
        "setup.start.squads[1].unit: unknown unit \"hovercraft\""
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

    squads[1] = group("at_gun", vec2(1.0, 1.0), 1);
    assert_eq!(
        error(&battle(squads.clone())),
        "setup.start.squads[1].unit: AT gun is placed facing a way: put it in start.defense"
    );

    squads[1] = group("apc", vec2(9.0, 1.0), 1);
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
        "setup.start.squads[1].order.building: APC can't garrison"
    );
    squads[1].unit = "rifle_squad".into();
    squads[1].order = SquadOrder::Garrison {
        building: DestructibleId(3),
    };
    assert_eq!(
        error(&battle(squads.clone())),
        "setup.start.squads[1].order.building: no such building: 3"
    );

    squads[1].order = SquadOrder::hold_zone(crate::zones::ZoneRef {
        index: 1,
        version: 1,
    });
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
        check(&|a| a.waves[0].groups[0].unit = "hovercraft".into()),
        "setup.attack.waves[0].groups[0].unit: unknown unit \"hovercraft\""
    );
    assert_eq!(
        check(&|a| a.waves[0].groups[0].count = 0),
        "setup.attack.waves[0].groups[0].count: must be at least 1"
    );
    assert_eq!(
        check(&|a| a.waves[0].groups[0].unit = "at_gun".into()),
        "setup.attack.waves[0].groups[0].unit: AT gun never moves: it can't attack"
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
fn a_front_names_its_entries_and_the_sector_that_opens_it() {
    let front = |entries: &[&str], sector: &str| FrontDef {
        entries: entries.iter().map(|&e| e.into()).collect(),
        opens: OpensDef::Taken {
            sector: sector.into(),
        },
    };
    let mut s = mission(prep());
    s.attack.fronts = vec![front(&["East"], "Sector W")];
    let (m, _) = s.validate(&shipped_content(), &map()).unwrap();
    assert_eq!(m.fronts.len(), 1);
    assert_eq!(m.fronts[0].opens, SectorId(0));
    // The wave from the east entry is the front's.
    assert_eq!(m.waves[0].groups[0].front, FrontId(1));
    // The main front by default.
    let (m, _) = mission(prep())
        .validate(&shipped_content(), &map())
        .unwrap();
    assert_eq!(m.waves[0].groups[0].front, FrontId::MAIN);

    let check = |fronts: Vec<FrontDef>| {
        let mut s = mission(prep());
        s.attack.fronts = fronts;
        error(&s)
    };
    assert_eq!(
        check(vec![front(&["North"], "Sector W")]),
        "setup.attack.fronts[0].entries[0]: no entry named \"North\""
    );
    assert_eq!(
        check(vec![
            front(&["East"], "Sector W"),
            front(&["West", "East"], "Sector W")
        ]),
        "setup.attack.fronts[1].entries[1]: \"East\" is in another front already"
    );
    assert_eq!(
        check(vec![front(&[], "Sector W")]),
        "setup.attack.fronts[0].entries: a front needs an entry"
    );
    assert_eq!(
        check(vec![front(&["East"], "Old town")]),
        "setup.attack.fronts[0].opens.sector: no sector named \"Old town\""
    );
    // And it reads from JSON.
    let json = serde_json::json!({ "entries": ["East"], "opens": { "kind": "taken", "sector": "Sector W" } });
    let def: FrontDef = serde_json::from_value(json).unwrap();
    assert_eq!(def, front(&["East"], "Sector W"));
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
    assert_eq!(m.limits, []);
    // Limits read from JSON and resolve to the structures for sale.
    let mut p = prep();
    p.structures.push("artillery_gun".into());
    p.limits = serde_json::from_str(r#"{ "artillery_gun": 3 }"#).unwrap();
    let (m, _) = mission(p).validate(&shipped_content(), &map()).unwrap();
    let gun = shipped_content().structure_id("artillery_gun").unwrap();
    assert_eq!(m.limits, [(gun, 3)]);
    assert_eq!(m.limit(gun), Some(3));
    assert_eq!(m.limit(crate::core::ids::StructureDefId(0)), None);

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
    p.units.push("hovercraft".into());
    assert_eq!(
        error(&mission(p)),
        "setup.start.units[2]: unknown unit \"hovercraft\""
    );
    let mut p = prep();
    p.structures.push("wall".into());
    assert_eq!(
        error(&mission(p)),
        "setup.start.structures[1]: unknown structure \"wall\""
    );
    let limited = |id: &str, most: u32| {
        let mut p = prep();
        p.structures.push("artillery_gun".into());
        p.limits.insert(id.into(), most);
        error(&mission(p))
    };
    assert_eq!(
        limited("wall", 2),
        "setup.start.limits.wall: unknown unit or structure \"wall\""
    );
    assert_eq!(
        limited("tank", 2),
        "setup.start.limits.tank: tank isn't for sale: add it to start.units"
    );
    assert_eq!(
        limited("mg_team", 0),
        "setup.start.limits.mg_team: must be at least 1 (to sell none, leave it out of start.units)"
    );
    assert_eq!(
        limited("drone_station", 2),
        "setup.start.limits.drone_station: drone_station isn't for sale: add it to start.structures"
    );
    assert_eq!(
        limited("sandbags", 2),
        "setup.start.limits.sandbags: sandbags is a line: only a structure of one piece can have a limit"
    );
    assert_eq!(
        limited("artillery_gun", 0),
        "setup.start.limits.artillery_gun: must be at least 1 (to sell none, leave it out of start.structures)"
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
    assert_eq!(m.commander, crate::mission::CommanderKind::doctrine(id));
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
fn phases_name_doctrines_in_order_each_until_its_condition() {
    use crate::mission::{CommanderKind, DoctrinePhase, Until};
    use crate::setup::{PhaseDef, UntilDef};
    let content = shipped_content();
    let id = |d: &str| content.doctrine_id(d).unwrap();
    let phase = |ids: &[&str], until: Option<UntilDef>| PhaseDef {
        doctrines: ids.iter().map(|&d| d.to_string()).collect(),
        stint: None,
        until,
    };
    let with = |phases: Vec<PhaseDef>| {
        let mut s = mission(prep());
        s.attack.waves[0].groups[0].order = None;
        s.attack.phases = phases;
        s
    };
    let s = with(vec![
        phase(&["recon_in_force"], Some(UntilDef::Wave { wave: 1 })),
        phase(&["steamroller", "broad_front"], None),
    ]);
    let (m, _) = s.validate(&content, &map()).unwrap();
    assert_eq!(
        m.commander,
        CommanderKind::Commanded(vec![
            DoctrinePhase {
                doctrines: vec![id("recon_in_force")],
                stint: 1,
                until: Until::Wave(1),
            },
            DoctrinePhase {
                doctrines: vec![id("steamroller"), id("broad_front")],
                stint: 1,
                until: Until::End,
            },
        ])
    );
    let taken = UntilDef::Taken {
        sector: "Sector W".into(),
    };
    let check = |phases: Vec<PhaseDef>| error(&with(phases));
    assert_eq!(
        check(vec![phase(&["steamroller"], Some(taken.clone()))]),
        "setup.attack.phases[0].until: the last phase lasts to the end: no until"
    );
    assert_eq!(
        check(vec![
            phase(&["steamroller"], None),
            phase(&["recon_in_force"], None)
        ]),
        "setup.attack.phases[0].until: every phase but the last needs one"
    );
    assert_eq!(
        check(vec![phase(&[], None)]),
        "setup.attack.phases[0].doctrines: name at least one"
    );
    assert_eq!(
        check(vec![phase(&["steamroller", "steamroller"], None)]),
        "setup.attack.phases[0].doctrines: \"steamroller\" is named twice"
    );
    assert_eq!(
        check(vec![
            phase(&["steamroller"], Some(UntilDef::Wave { wave: 2 })),
            phase(&["broad_front"], None),
        ]),
        "setup.attack.phases[0].until.wave: must be between 1 and 1 (the waves), got 2"
    );
    assert_eq!(
        check(vec![
            phase(
                &["steamroller"],
                Some(UntilDef::Taken {
                    sector: "Nowhere".into()
                })
            ),
            phase(&["broad_front"], None),
        ]),
        "setup.attack.phases[0].until.sector: no sector named \"Nowhere\""
    );
    assert_eq!(
        check(vec![
            phase(&["steamroller"], Some(taken)),
            phase(&["steamrolle"], None),
        ]),
        "setup.attack.phases[1].doctrines: no doctrine \"steamrolle\""
    );
    let mut both = with(vec![phase(&["steamroller"], None)]);
    both.attack.doctrine = Some("steamroller".into());
    assert_eq!(
        error(&both),
        "setup.attack.phases: give a doctrine or phases, not both"
    );
}

#[test]
fn a_doctrine_may_send_a_wave_group_to_another_entry() {
    let content = shipped_content();
    let routed = |or: &[&str], doctrine: bool| {
        let mut s = mission(prep());
        if doctrine {
            s.attack.doctrine = Some("steamroller".into());
            s.attack.waves[0].groups[0].order = None;
        }
        s.attack.waves[0].groups[0].or = or.iter().map(|&e| e.to_string()).collect();
        s
    };
    let (m, _) = routed(&["West"], true).validate(&content, &map()).unwrap();
    // East (1) by default, West (0) as the other.
    assert_eq!(m.waves[0].groups[0].entry, 1);
    assert_eq!(m.waves[0].groups[0].entries, 0b11);
    assert_eq!(
        error(&routed(&["Nowhere"], true)),
        "setup.attack.waves[0].groups[0].or: no entry named \"Nowhere\""
    );
    assert_eq!(
        error(&routed(&["West"], false)),
        "setup.attack.waves[0].groups[0].or: only a doctrine sends a wave elsewhere"
    );
}

#[test]
fn check_lists_a_problem_per_part_and_validate_gives_the_first() {
    let mut setup = mission(Prep {
        deploy: vec!["Nowhere".into()],
        ..prep()
    });
    setup.home.defender = vec2(-5.0, 1.0);
    setup.attack.waves[0].groups[0].from = "North".into();
    let problems = setup.check(&shipped_content(), &map());
    let fields: Vec<&str> = problems.iter().map(|p| p.field.as_str()).collect();
    assert_eq!(
        fields,
        [
            "home.defender",
            "start.deploy[0]",
            "attack.waves[0].groups[0].from"
        ]
    );
    assert_eq!(
        setup.validate(&shipped_content(), &map()).unwrap_err(),
        problems[0]
    );
    assert_eq!(
        mission(prep()).check(&shipped_content(), &map()),
        Vec::new()
    );
}
