//! The mission's abilities: each problem by its field, the ways to an asset, air entries
//! and command points.

use super::*;
use crate::testing::{TestMap, at, shipped_content};

/// A map with one air entry, `West air`.
fn map() -> Map {
    Map::load(
        &TestMap::open(20, 20)
            .air_entry("West air", at(0.0, 20.0))
            .build(),
    )
    .unwrap()
}

/// The structures every test mission sells: each ability's building.
fn sold(content: &Content) -> Vec<StructureDefId> {
    ["artillery_gun", "drone_station", "air_control_post"]
        .iter()
        .map(|id| content.structure_id(id).unwrap())
        .collect()
}

fn side(uses: &[&str], start: u32, every: Scalar, max: u32) -> SideAbilitiesDef {
    SideAbilitiesDef {
        uses: uses.iter().map(|s| (*s).to_owned()).collect(),
        command_points: Some(CommandPointsDef { start, every, max }),
        air_entries: vec!["West air".into()],
        paratroopers: None,
        assets: Vec::new(),
    }
}

fn check(def: &AbilitiesDef, content: &Content) -> Result<PerSide<SideAbilities>, FieldError> {
    let sells = sold(content);
    abilities(
        def,
        content,
        &Context {
            map: &map(),
            player: Side::Defender,
            sells: Some(&sells),
        },
    )
}

fn error(def: &AbilitiesDef) -> String {
    let e = check(def, &shipped_content()).unwrap_err();
    format!("setup.{}: {}", e.field, e.problem)
}

fn defender(s: SideAbilitiesDef) -> AbilitiesDef {
    AbilitiesDef {
        defender: Some(s),
        attacker: None,
    }
}

#[test]
fn each_problem_names_its_field() {
    assert_eq!(
        error(&defender(side(
            &["artillery_barrage", "recon_drone", "air_strik"],
            3,
            15.0,
            10
        ))),
        "setup.abilities.defender.use[2]: no ability \"air_strik\""
    );
    assert_eq!(
        error(&defender(side(
            &[
                "recon_drone",
                "artillery_barrage",
                "air_strike",
                "recon_drone"
            ],
            3,
            15.0,
            10
        ))),
        "setup.abilities.defender.use[3]: \"recon_drone\" is listed twice"
    );
    let mut gun = side(&["artillery_barrage"], 8, 20.0, 6);
    gun.assets = vec![piece("artillery_gun")];
    assert_eq!(
        error(&AbilitiesDef {
            defender: None,
            attacker: Some(gun),
        }),
        "setup.abilities.attacker.commandPoints: start (8) is more than max (6)"
    );
    assert_eq!(
        error(&defender(side(&[], 0, 0.5, 6))),
        "setup.abilities.defender.commandPoints: every must be between 1 and 600, got 0.5"
    );
    assert_eq!(
        error(&defender(side(&[], 0, 10.0, 100))),
        "setup.abilities.defender.commandPoints: max must be between 1 and 99, got 100"
    );
}

fn piece(structure: &str) -> DefenseStructure {
    DefenseStructure::Piece(crate::setup::DefensePiece {
        structure: structure.into(),
        at: crate::core::grid::Cell { x: 2, y: 2 },
        turned: false,
        length: None,
    })
}

#[test]
fn an_ability_needs_a_way_to_its_assets_and_a_plane_an_air_entry() {
    // The attacker is sold nothing: its barrage needs a gun the mission places.
    let barrage = side(&["artillery_barrage"], 0, 10.0, 5);
    assert_eq!(
        error(&AbilitiesDef {
            defender: None,
            attacker: Some(barrage.clone()),
        }),
        "setup.abilities.attacker.use[0]: Artillery barrage comes from artillery_gun: place one in assets or sell one in prep"
    );
    let mut placed = barrage;
    placed.assets = vec![piece("artillery_gun")];
    assert!(
        check(
            &AbilitiesDef {
                defender: None,
                attacker: Some(placed.clone()),
            },
            &shipped_content()
        )
        .is_ok()
    );
    placed.assets = vec![piece("gun")];
    assert_eq!(
        error(&AbilitiesDef {
            defender: None,
            attacker: Some(placed),
        }),
        "setup.abilities.attacker.assets[0]: unknown structure \"gun\""
    );
    let mut air = side(&["air_strike"], 0, 10.0, 5);
    air.air_entries = vec!["East air".into()];
    assert_eq!(
        error(&defender(air.clone())),
        "setup.abilities.defender.airEntries[0]: no air entry named \"East air\""
    );
    air.air_entries.clear();
    assert_eq!(
        error(&defender(air)),
        "setup.abilities.defender.use[0]: Air strike's plane needs an air entry: list one in airEntries"
    );
}

#[test]
fn without_command_points_a_side_earns_nothing() {
    let mut s = side(&["recon_drone", "air_strike"], 0, 10.0, 5);
    s.command_points = None;
    let ok = check(&defender(s), &shipped_content()).unwrap();
    assert_eq!(ok.defender.points, CommandPointRules::default());
    assert_eq!(ok.defender.air_entries, [0]);
}

#[test]
fn a_mission_may_name_its_paratroopers() {
    let content = shipped_content();
    let named = |unit: &str| {
        let mut s = side(&["recon_drone"], 0, 10.0, 5);
        s.paratroopers = Some(unit.into());
        defender(s)
    };
    let ok = check(&named("engineers"), &content).unwrap();
    assert_eq!(
        ok.defender.paratroopers,
        Some(content.unit_id("engineers").unwrap())
    );
    assert_eq!(
        error(&named("marines")),
        "setup.abilities.defender.paratroopers: unknown unit \"marines\""
    );
    assert_eq!(
        error(&named("tank")),
        "setup.abilities.defender.paratroopers: Tank can't jump: only soldiers on foot can"
    );
}

#[test]
fn at_most_nine_abilities_per_side() {
    let mut def = shipped_content_def_with(10);
    let content = crate::content::Content::load(&def.0).unwrap();
    let ids: Vec<&str> = def.1.iter().map(String::as_str).collect();
    let e = check(&defender(side(&ids, 0, 10.0, 5)), &content).unwrap_err();
    assert_eq!(e.field, "abilities.defender.use[9]");
    def.1.truncate(9);
    let ids: Vec<&str> = def.1.iter().map(String::as_str).collect();
    let ok = check(&defender(side(&ids, 0, 10.0, 5)), &content).unwrap();
    assert_eq!(ok.defender.uses.len(), 9);
}

/// The shipped content with `n` copies of the barrage (`b0`, `b1`, …), and their ids.
fn shipped_content_def_with(n: usize) -> (crate::content::ContentDef, Vec<String>) {
    let mut def = crate::testing::shipped_content_def();
    let barrage = def.abilities[0].clone();
    let ids: Vec<String> = (0..n).map(|i| format!("b{i}")).collect();
    for id in &ids {
        def.abilities.push(crate::content::AbilityDef {
            id: id.clone(),
            ..barrage.clone()
        });
    }
    (def, ids)
}

#[test]
fn a_mission_without_the_block_has_no_abilities_and_no_points() {
    let none = check(&AbilitiesDef::default(), &shipped_content()).unwrap();
    for s in Side::BOTH {
        assert_eq!(*none.of(s), SideAbilities::default());
    }
    let json: AbilitiesDef = serde_json::from_str(
        r#"{ "defender": { "use": ["recon_drone"], "commandPoints": { "start": 1, "every": 15, "max": 10 } } }"#,
    )
    .unwrap();
    let some = check(&json, &shipped_content()).unwrap();
    assert_eq!(some.defender.points.every, Duration(300));
    assert_eq!(some.attacker, SideAbilities::default());
}
