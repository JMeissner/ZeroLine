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

fn rally() -> PerSide<Vec2> {
    PerSide {
        defender: vec2(1.0, 1.0),
        attacker: vec2(19.0, 3.0),
    }
}

fn error(setup: &MissionSetup) -> String {
    SetupError::Setup(setup.validate(&shipped_content(), &map()).unwrap_err()).to_string()
}

fn battle(squads: Vec<SquadGroup>) -> MissionSetup {
    MissionSetup::assault(squads, rally())
}

fn prep() -> Prep {
    Prep {
        budget: 2000,
        deploy: vec!["Sector W".into()],
        units: vec!["rifle_squad".into(), "mg_team".into()],
        structures: vec!["sandbags".into()],
        attack: vec![group("mg_team", vec2(17.0, 3.0), 1)],
    }
}

fn mission(prep: Prep) -> MissionSetup {
    MissionSetup {
        player: Side::Defender,
        rally: rally(),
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
    assert_ne!(mission.attack, []);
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
fn rally_points_must_be_on_ground_everyone_can_enter() {
    let mut s = battle(vec![group("rifle_squad", vec2(1.0, 1.0), 1)]);
    assert!(s.validate(&shipped_content(), &map()).is_ok());
    s.rally.attacker = vec2(13.0, 3.0);
    assert_eq!(
        error(&s),
        "setup.rally.attacker: Vehicle can't stand on ford"
    );
    s.rally.attacker = vec2(9.0, 1.0);
    assert_eq!(
        error(&s),
        "setup.rally.attacker: On foot can't stand on water"
    );
    s.rally.defender = vec2(-1.0, 1.0);
    assert_eq!(
        error(&s),
        "setup.rally.defender: (-1, 1) is outside the map"
    );
}

#[test]
fn a_prep_mission_is_checked() {
    let (m, groups) = mission(prep())
        .validate(&shipped_content(), &map())
        .unwrap();
    assert_eq!(groups, []);
    assert_eq!(m.opens, Phase::Prep);
    assert_eq!(m.attack.len(), 1);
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
    let mut p = prep();
    p.attack[0].side = Side::Defender;
    assert_eq!(
        error(&mission(p)),
        "setup.start.attack[0].side: the attack is the attacker's, got defender"
    );
    let mut p = prep();
    p.attack[0].count = 1000;
    assert_eq!(
        error(&mission(p)),
        "setup.start.attack[0].at: not enough room for 4000 agents within 200 m"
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
