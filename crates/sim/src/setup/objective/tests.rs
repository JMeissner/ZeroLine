use super::*;
use crate::core::math::vec2;
use crate::setup::{Attack, MissionSetup, Prep, SetupError, Start, WaveDef, WaveGroupDef};
use crate::testing::{TestMap, rect, shipped_content};

/// 36 × 16 m: sectors W and X (the defender's) west of a river, E (the attacker's) east,
/// a bridge and a hut.
fn map() -> Map {
    Map::load(
        &TestMap::rows(&["............~~...."; 8])
            .sectors(&["WWWWWWWWWWXXXXEEEE"; 8])
            .entry("East", vec2(35.0, 3.0))
            .bridge("Bridge", rect(11, 0, 4, 1))
            .building("Hut", rect(16, 1, 1, 1), 2)
            .build(),
    )
    .unwrap()
}

fn setup() -> MissionSetup {
    MissionSetup {
        player: Side::Defender,
        home: PerSide {
            defender: vec2(1.0, 1.0),
            attacker: vec2(35.0, 3.0),
        },
        territory: PerSide {
            defender: vec!["Sector W".into(), "Sector X".into()],
            attacker: vec!["Sector E".into()],
        },
        attack: Attack {
            interval: 60.0,
            phases: Vec::new(),
            generate: None,
            fronts: Vec::new(),
            waves: vec![WaveDef {
                groups: vec![WaveGroupDef {
                    unit: "rifle_squad".into(),
                    count: 1,
                    from: "East".into(),
                    or: Vec::new(),
                    order: Some(crate::forces::SquadOrder::MoveTo { to: vec2(1.0, 1.0) }),
                }],
            }],
            doctrine: None,
        },
        abilities: crate::setup::AbilitiesDef::default(),
        command_post: Some(crate::setup::CommandPostDef {
            at: vec2(10.0, 10.0),
        }),
        supplies: crate::setup::SuppliesDef::default(),
        briefing: Some(Briefing {
            name: "Test".into(),
            text: "Hold.".into(),
        }),
        objective: Some(ObjectiveDef::HoldTheLine {
            keep: vec!["Sector W".into()],
            seconds: 120.0,
        }),
        score: Some(ScoreDef {
            per: ScoreWeights {
                held: 400,
                retaken: 200,
                kept: 10,
                supplies: 1,
                seconds_left: 5,
            },
            tiers: TierThresholds {
                silver: 1800,
                gold: 2400,
                platinum: 3000,
                diamond: 3400,
            },
        }),
        start: Start::Prep(Prep {
            budget: 500,
            deploy: vec!["Sector W".into()],
            units: vec!["rifle_squad".into()],
            structures: Vec::new(),
            limits: std::collections::BTreeMap::new(),
            defense: crate::setup::Defense::default(),
        }),
    }
}

fn error(setup: &MissionSetup) -> String {
    SetupError::Setup(setup.validate(&shipped_content(), &map()).unwrap_err()).to_string()
}

fn demolish(bridges: &[&str], keep: &[&str]) -> ObjectiveDef {
    ObjectiveDef::Demolish {
        bridges: bridges.iter().map(|s| (*s).to_owned()).collect(),
        keep: keep.iter().map(|s| (*s).to_owned()).collect(),
        seconds: 300.0,
    }
}

#[test]
fn a_valid_objective_resolves_its_names() {
    let (mission, _) = setup().validate(&shipped_content(), &map()).unwrap();
    let o = mission.objective.unwrap();
    assert_eq!(o.kind, ObjectiveKind::HoldTheLine);
    assert_eq!(o.keep, [SectorId(0)]);
    assert_eq!(o.seconds, Duration(2400));
    assert_eq!(o.score.tiers.gold, 2400);
    assert_eq!(mission.briefing.unwrap().name, "Test");
    let mut s = setup();
    s.objective = Some(demolish(&["Bridge"], &["Sector W", "Sector X"]));
    let (mission, _) = s.validate(&shipped_content(), &map()).unwrap();
    let o = mission.objective.unwrap();
    assert_eq!(o.kind.bridges(), [DestructibleId(0)]);
    assert_eq!(o.keep, [SectorId(0), SectorId(1)]);
}

#[test]
fn a_setup_without_the_block_has_no_objective() {
    let mut s = setup();
    s.objective = None;
    s.score = None;
    s.briefing = None;
    let (mission, _) = s.validate(&shipped_content(), &map()).unwrap();
    assert_eq!(mission.objective, None);
    assert_eq!(mission.briefing, None);
}

/// A change to the valid setup, and the error it makes.
type Case = (Box<dyn Fn(&mut MissionSetup)>, &'static str);

#[test]
fn each_problem_names_its_field() {
    let cases: Vec<Case> = vec![
        (
            Box::new(|s| s.player = Side::Attacker),
            "setup.objective: an objective needs the player to defend",
        ),
        (
            Box::new(|s| s.attack = Attack::default()),
            "setup.objective: an objective needs an attack",
        ),
        (
            Box::new(|s| {
                s.objective = Some(ObjectiveDef::HoldTheLine {
                    keep: vec!["Sector W".into(), "Sector E".into()],
                    seconds: 120.0,
                });
            }),
            "setup.objective.keep[1]: \"Sector E\" isn't the defender's at the start",
        ),
        (
            Box::new(|s| {
                s.objective = Some(ObjectiveDef::HoldTheLine {
                    keep: vec!["Sector Q".into()],
                    seconds: 120.0,
                });
            }),
            "setup.objective.keep[0]: no sector named \"Sector Q\"",
        ),
        (
            Box::new(|s| {
                s.objective = Some(ObjectiveDef::HoldTheLine {
                    keep: vec!["Sector W".into(), "Sector W".into()],
                    seconds: 120.0,
                });
            }),
            "setup.objective.keep[1]: \"Sector W\" is named twice",
        ),
        (
            Box::new(|s| {
                s.objective = Some(ObjectiveDef::HoldTheLine {
                    keep: Vec::new(),
                    seconds: 120.0,
                });
            }),
            "setup.objective.keep: name at least one sector",
        ),
        (
            Box::new(|s| s.objective = Some(demolish(&["Hut"], &["Sector W"]))),
            "setup.objective.bridges[0]: \"Hut\" is a building, not a bridge",
        ),
        (
            Box::new(|s| s.objective = Some(demolish(&["Bridge", "Bridge"], &["Sector W"]))),
            "setup.objective.bridges[1]: \"Bridge\" is named twice",
        ),
        (
            Box::new(|s| s.objective = Some(demolish(&[], &["Sector W"]))),
            "setup.objective.bridges: name at least one bridge",
        ),
        (
            Box::new(|s| {
                s.objective = Some(ObjectiveDef::HoldTheLine {
                    keep: vec!["Sector W".into()],
                    seconds: 30.0,
                });
            }),
            "setup.objective.seconds: must be between 60 and 3600, got 30",
        ),
        (
            Box::new(|s| s.score = None),
            "setup.score: an objective needs a score",
        ),
        (
            Box::new(|s| {
                s.objective = None;
            }),
            "setup.score: a score needs an objective",
        ),
        (
            Box::new(|s| s.score.as_mut().unwrap().tiers.gold = 1000),
            "setup.score.tiers: gold (1000) must be more than silver (1800)",
        ),
        (
            Box::new(|s| s.score.as_mut().unwrap().per.kept = 20_000),
            "setup.score.per.kept: must be at most 10000, got 20000",
        ),
        (
            Box::new(|s| s.briefing.as_mut().unwrap().name = " ".into()),
            "setup.briefing.name: must not be empty",
        ),
        (
            Box::new(|s| s.briefing.as_mut().unwrap().text = "x".repeat(512)),
            "setup.briefing.text: is 512 characters, more than 400",
        ),
    ];
    for (change, expected) in cases {
        let mut s = setup();
        change(&mut s);
        assert_eq!(error(&s), expected);
    }
}

#[test]
fn an_objective_needs_a_prep_mission() {
    let mut s = setup();
    s.start = Start::Assault { squads: Vec::new() };
    assert_eq!(
        error(&s),
        "setup.objective: an objective needs a mission that starts in prep"
    );
}
