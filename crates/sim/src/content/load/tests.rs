//! Tests of content validation: one small `ContentDef` per check.

use super::*;
use crate::content::defs::UnitDef;
use crate::testing::{TestContent, shipped_content_def};

fn messages(def: &ContentDef) -> Vec<String> {
    match Content::load(def) {
        Ok(_) => Vec::new(),
        Err(problems) => problems.iter().map(ToString::to_string).collect(),
    }
}

#[test]
fn the_shipped_content_parses_and_is_valid() {
    let def = shipped_content_def();
    let content = Content::load(&def).expect("content/*.json is valid");
    assert_eq!(content.units().count(), 6);
    let armor = content.unit_id("light_armor").unwrap();
    assert_eq!(content.class_of(armor).id, "vehicle");
    assert!(!content.class_of(armor).passable(GroundKind::Ford));
    assert_eq!(
        content
            .class_of(content.unit_id("rifle_squad").unwrap())
            .cost(GroundKind::Ford),
        Some(2.5)
    );
}

#[test]
fn ids_must_be_snake_case_and_unique() {
    let def = TestContent::new()
        .unit("rifle_squad", "foot")
        .unit("rifle_squad", "foot")
        .unit("Rifle", "foot")
        .unit("", "foot")
        .build();
    assert_eq!(
        messages(&def),
        [
            "unit \"rifle_squad\": id is used twice",
            "unit \"Rifle\": id must be snake_case (a-z, 0-9 and _)",
            "unit \"\": id is empty",
            "unit \"\": name is empty",
        ]
    );
}

#[test]
fn names_must_not_be_empty() {
    let mut def = TestContent::new().unit("mg_team", "foot").build();
    def.units[0].name = " ".into();
    assert_eq!(messages(&def), ["unit \"mg_team\": name is empty"]);
}

#[test]
fn unit_values_are_checked() {
    let mut def = TestContent::new().unit("light_armor", "foot").build();
    def.units[0].speed = 0.0;
    def.units[0].squad_size = 51;
    def.units[0].radius = Scalar::NAN;
    assert_eq!(
        messages(&def),
        [
            "unit \"light_armor\": squadSize must be between 1 and 50, got 51",
            "unit \"light_armor\": speed must be positive, got 0",
            "unit \"light_armor\": radius must be between 0.1 and 5, got NaN",
        ]
    );
}

#[test]
fn movement_classes_must_resolve() {
    let def = TestContent::new().unit("at_team", "boots").build();
    assert_eq!(
        messages(&def),
        ["unit \"at_team\": unknown movement class \"boots\""]
    );
}

#[test]
fn costs_are_in_range_and_open_ground_is_passable() {
    let mut def = TestContent::new().build();
    let vehicle = &mut def.movement.classes[1];
    vehicle.cost.road = Cost::Factor(0.0);
    vehicle.cost.open = Cost::IMPASSABLE;
    assert_eq!(
        messages(&def),
        [
            "movement class \"vehicle\": cost of road must be between 0.25 and 10, got 0",
            "movement class \"vehicle\": open ground must be passable",
        ]
    );
}

#[test]
fn steering_values_are_checked() {
    let mut def = TestContent::new().build();
    def.movement.steering.spacing = 0.0;
    def.movement.steering.lookahead = 0;
    assert_eq!(
        messages(&def),
        [
            "steering: spacing must be positive, got 0",
            "steering: lookahead must be between 1 and 16, got 0",
        ]
    );
}

#[test]
fn there_is_at_least_one_unit_and_class() {
    let mut def = TestContent::new().build();
    def.units.clear();
    def.movement.classes.clear();
    assert_eq!(
        messages(&def),
        ["content: no units", "content: no movement classes"]
    );
    let mut def = TestContent::new().build();
    def.weapons.clear();
    def.units.clear();
    assert!(messages(&def).contains(&"content: no weapons".to_owned()));
}

#[test]
fn unknown_fields_are_rejected() {
    let units =
        include_str!("../../../../../content/units.json").replacen("\"radius\"", "\"size\"", 1);
    assert!(serde_json::from_str::<Vec<UnitDef>>(&units).is_err());
}

#[test]
fn weapons_are_checked() {
    let mut def = TestContent::new().build();
    let w = &mut def.weapons[2];
    assert_eq!(w.id, "smg");
    w.accuracy.far = 0.5;
    w.range = 0.0;
    w.interval = 0.01;
    w.penetration = 4;
    def.weapons[1].id = "rifle".into();
    assert_eq!(
        messages(&def),
        [
            "weapon \"rifle\": id is used twice",
            "weapon \"smg\": range must be between 1 and 500, got 0",
            "weapon \"smg\": interval must be at least one tick (0.05 s), got 0.01",
            "weapon \"smg\": accuracy far (0.5) is above near (0.4)",
            "weapon \"smg\": penetration must be between 0 and 3, got 4",
        ]
    );
}

#[test]
fn units_need_a_known_weapon_they_can_see_to_the_end_of() {
    let mut def = TestContent::new()
        .unit("rifle_squad", "foot")
        .unit("mg_team", "foot")
        .build();
    def.units[0].weapon = "bazooka".into();
    def.units[1].weapon = "mg".into();
    def.units[1].sight = 120.0;
    def.units[1].health = 0.0;
    assert_eq!(
        messages(&def),
        [
            "unit \"rifle_squad\": unknown weapon \"bazooka\"",
            "unit \"mg_team\": health must be positive, got 0",
            "unit \"mg_team\": weapon range 150 is beyond its sight 120",
        ]
    );
}

#[test]
fn combat_rules_are_checked() {
    let mut def = TestContent::new().build();
    def.combat.cover.forest = 1.0;
    def.combat.hill.sight = 0.5;
    def.combat.scan_interval = 0.0;
    assert_eq!(
        messages(&def),
        [
            "combat: cover of forest must be between -1 and 0.9, got 1",
            "combat: hill sight must be between 1 and 2, got 0.5",
            "combat: scanInterval must be positive, got 0",
        ]
    );
}

#[test]
fn loaded_weapons_count_in_ticks() {
    let content = Content::load(&shipped_content_def()).unwrap();
    let rifle = content.weapon_of(content.unit_id("rifle_squad").unwrap());
    assert_eq!(rifle.id, "rifle");
    assert_eq!(rifle.interval.0, 50);
    assert_eq!(rifle.aim.0, 12);
    assert_eq!(content.combat().scan.0, 10);
    assert!(content.combat().blocks_sight(GroundKind::Forest));
    assert!(!content.combat().blocks_sight(GroundKind::Rubble));
}
