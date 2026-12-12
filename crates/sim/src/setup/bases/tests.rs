use super::*;
use crate::core::math::vec2;
use crate::setup::{MissionSetup, Start};
use crate::testing::{TestMap, shipped_content};

/// 80 × 40 m: the defender's W and X, the attacker's E; water across X's south.
fn map() -> Map {
    let rows: Vec<String> = (0..20)
        .map(|y| {
            let x = if y < 12 { "." } else { "~" };
            ".".repeat(20) + &x.repeat(10) + &".".repeat(10)
        })
        .collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let sectors = "W".repeat(20) + &"X".repeat(10) + &"E".repeat(10);
    let map = TestMap::rows(&rows).sectors(&[sectors.as_str(); 20]);
    Map::load(&map.build()).unwrap()
}

fn setup(at: Vec2) -> MissionSetup {
    MissionSetup {
        command_post: Some(CommandPostDef { at }),
        ..MissionSetup::assault(
            Vec::new(),
            PerSide {
                defender: vec2(31.0, 31.0),
                attacker: vec2(75.0, 20.0),
            },
            PerSide {
                defender: vec!["Sector W".into(), "Sector X".into()],
                attacker: vec!["Sector E".into()],
            },
        )
    }
}

fn error(setup: &MissionSetup) -> String {
    let e = setup.validate(&shipped_content(), &map()).unwrap_err();
    format!("{}: {}", e.field, e.problem)
}

#[test]
fn the_command_post_stands_with_its_middle_where_it_was_put() {
    let (mission, _) = setup(vec2(20.0, 12.0))
        .validate(&shipped_content(), &map())
        .unwrap();
    let post = mission.command_post.unwrap();
    assert_eq!(post.side, Side::Defender);
    let b = post.footprint.bounds();
    assert_eq!((b.min, b.max), (Cell { x: 8, y: 4 }, Cell { x: 11, y: 7 }));
    assert_eq!(map().footprint_center(&post.footprint), vec2(20.0, 12.0));
}

#[test]
fn each_problem_with_the_command_post_is_named() {
    let at = |x, y| error(&setup(vec2(x, y)));
    assert_eq!(
        at(90.0, 12.0),
        "commandPost.at: (90, 12) is outside the map"
    );
    assert_eq!(
        at(70.0, 12.0),
        "commandPost.at: stands in \"Sector E\", which the player can lose: put it in Sector W or Sector X"
    );
    assert_eq!(
        at(50.0, 24.0),
        "commandPost.at: Command post can't go on water"
    );
    assert_eq!(at(30.0, 30.0), "commandPost.at: covers the player's home");
}

#[test]
fn the_rules_for_supplies_are_checked() {
    let check = |change: &dyn Fn(&mut SuppliesDef)| {
        let mut def = SuppliesDef::default();
        change(&mut def);
        supplies(&def, Side::Defender, 340).map_err(|e| format!("{}: {}", e.field, e.problem))
    };
    let rules = check(&|d| d.attacker.start = 200).unwrap();
    assert_eq!(
        rules.start,
        PerSide {
            defender: 340,
            attacker: 200
        }
    );
    assert_eq!(rules.bounty, 0.0);
    assert_eq!(
        check(&|d| d.bounty = -1.0),
        Err("supplies.bounty: must be between 0 and 10, got -1".into())
    );
    assert_eq!(
        check(&|d| d.max_squads.attacker = 0),
        Err("supplies.maxSquads.attacker: must be between 1 and 1000, got 0".into())
    );
}

#[test]
fn a_command_post_is_never_for_sale() {
    let text = include_str!("../../../../../content/debug/river-hold.json");
    let mut setup: MissionSetup = serde_json::from_str(text).unwrap();
    let Start::Prep(prep) = &mut setup.start else {
        panic!("river-hold starts in prep");
    };
    prep.structures.push("command_post".into());
    let map = Map::load(&crate::testing::river_town()).unwrap();
    let problems = setup.check(&shipped_content(), &map);
    let said = "command_post isn't for sale: the mission places it (commandPost)";
    assert!(problems.iter().any(|p| p.problem == said), "{problems:?}");
}
