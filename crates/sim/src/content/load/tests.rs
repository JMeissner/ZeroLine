//! Tests of content validation: one small `ContentDef` per check.

use super::*;
use crate::content::defs::UnitDef;
use crate::core::ids::UnitDefId;
use crate::testing::{TestContent, shipped_content_def};
mod abilities;
mod air;
mod doctrines;
mod guns;
mod helicopters;
mod stations;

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
    assert_eq!(content.units().count(), 19);
    let armor = content.unit_id("apc").unwrap();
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
fn dragons_teeth_stop_vehicles_and_barbed_wire_stops_infantry() {
    let content = Content::load(&shipped_content_def()).unwrap();
    let class = |unit: &str| content.class_of(content.unit_id(unit).unwrap());
    let (foot, vehicle) = (class("rifle_squad"), class("humvee"));
    assert!(!vehicle.passable(GroundKind::Teeth));
    assert_eq!(foot.cost(GroundKind::Teeth), Some(1.3));
    assert_eq!(foot.cost(GroundKind::BarbedWire), Some(5.0));
    assert!(vehicle.cost(GroundKind::BarbedWire) < foot.cost(GroundKind::BarbedWire));
    let wire = content.structure(content.structure_id("barbed_wire").unwrap());
    let (foot_id, vehicle_id) = (
        content
            .unit(content.unit_id("rifle_squad").unwrap())
            .movement,
        content.unit(content.unit_id("humvee").unwrap()).movement,
    );
    assert!(wire.crushed_by(vehicle_id));
    assert!(!wire.crushed_by(foot_id));
    let teeth = content.structure(content.structure_id("dragons_teeth").unwrap());
    assert!(!teeth.crushed_by(vehicle_id));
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
    let mut def = TestContent::new().unit("apc", "foot").build();
    def.units[0].speed = 0.0;
    def.units[0].squad_size = 51;
    def.units[0].radius = Scalar::NAN;
    assert_eq!(
        messages(&def),
        [
            "unit \"apc\": squadSize must be between 1 and 50, got 51",
            "unit \"apc\": speed must be positive, got 0",
            "unit \"apc\": radius must be between 0.1 and 5, got NaN",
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
    // Minefields name movement classes: without any, they'd name unknown ones. Abilities
    // name their structures; those that patrol, loiter or lift need their carriers.
    def.structures.clear();
    def.abilities.retain(|a| {
        !a.steps.iter().any(|s| {
            matches!(
                s,
                crate::content::StepDef::Patrol { .. }
                    | crate::content::StepDef::Loiter { .. }
                    | crate::content::StepDef::Pickup { .. }
            )
        })
    });
    for a in &mut def.abilities {
        a.assets = None;
        a.approach = crate::content::ApproachDef::None;
        a.carrier = None;
    }
    // Doctrines name their abilities.
    for d in &mut def.doctrines {
        d.support = crate::content::CallInsDef::default();
    }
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
fn units_need_a_known_weapon() {
    let mut def = TestContent::new()
        .unit("rifle_squad", "foot")
        .unit("mg_team", "foot")
        .build();
    def.units[0].weapon = "bazooka".into();
    def.units[1].weapon = "mg".into();
    def.units[1].health = 0.0;
    assert_eq!(
        messages(&def),
        [
            "unit \"rifle_squad\": unknown weapon \"bazooka\"",
            "unit \"mg_team\": health must be positive, got 0",
        ]
    );
}

#[test]
fn a_weapon_may_reach_past_its_units_sight() {
    // A sniper fires at what its side sees: its 300 m rifle on a 140 m sight loads.
    let mut def = TestContent::new().unit("sniper_team", "foot").build();
    def.units[0].weapon = "sniper_rifle".into();
    def.units[0].sight = 140.0;
    let content = Content::load(&def).expect("loads");
    let w = content.weapon_of(UnitDefId(0));
    assert!(w.range > content.unit(UnitDefId(0)).sight);
    assert_eq!(w.picks, crate::content::Picks::Valuable);
}

#[test]
fn weapon_blasts_are_checked() {
    let mut def = TestContent::new().build();
    let gun = def
        .weapons
        .iter_mut()
        .find(|w| w.id == "tank_gun")
        .expect("shipped");
    let blast = gun.blast.as_mut().expect("the tank gun bursts");
    blast.radius = 0.0;
    blast.scatter = 60.0;
    assert_eq!(
        messages(&def),
        [
            "weapon \"tank_gun\": blast radius must be between 0.5 and 20, got 0",
            "weapon \"tank_gun\": blast scatter must be between 0 and 50, got 60",
        ]
    );
}

#[test]
fn mines_name_the_movement_classes_that_set_them_off() {
    let mut def = TestContent::new().build();
    let field = def
        .structures
        .iter_mut()
        .find(|s| s.id == "at_mines")
        .expect("shipped");
    let crate::content::StructureEffectDef::Mines { triggered_by, .. } = &mut field.effect else {
        panic!("mines");
    };
    triggered_by.push("boat".into());
    assert_eq!(
        messages(&def),
        ["structure \"at_mines\": triggeredBy: unknown movement class \"boat\""]
    );
    let content = Content::load(&TestContent::new().build()).expect("loads");
    let (vehicle, _) = content
        .classes()
        .find(|(_, c)| c.id == "vehicle")
        .expect("shipped");
    let (foot, _) = content
        .classes()
        .find(|(_, c)| c.id == "foot")
        .expect("shipped");
    let at = content.structure_id("at_mines").expect("shipped");
    let mines = content.structure(at).mines().expect("mines");
    assert!(mines.triggered_by(vehicle) && !mines.triggered_by(foot));
    assert!(content.structure(at).hp().is_none());
}

#[test]
fn combat_rules_are_checked() {
    let mut def = TestContent::new().build();
    def.combat.cover.small.forest = 1.0;
    def.combat.hill.sight = 0.5;
    def.combat.scan_interval = 0.0;
    def.combat.short_sight = -1.0;
    def.combat.muzzle_flash = 0.0;
    assert_eq!(
        messages(&def),
        [
            "combat: small cover of forest must be between -1 and 0.9, got 1",
            "combat: shortSight must be between 0 and 100, got -1",
            "combat: seeOut must be between 0 and half the shortSight (-0.5), got 10",
            "combat: hill sight must be between 1 and 2, got 0.5",
            "combat: scanInterval must be positive, got 0",
            "combat: muzzleFlash must be positive, got 0",
        ]
    );
}

#[test]
fn see_out_is_at_most_half_the_short_sight() {
    let mut def = TestContent::new().build();
    def.combat.see_out = 13.0;
    assert_eq!(
        messages(&def),
        ["combat: seeOut must be between 0 and half the shortSight (12.5), got 13"]
    );
}

#[test]
fn wire_rules_are_checked_and_count_in_soldier_ticks() {
    let mut def = TestContent::new().build();
    def.combat.wire.work = 0.0;
    def.combat.wire.reach = 0.0;
    assert_eq!(
        messages(&def),
        [
            "combat: wire.work must be between 1 and 10000, got 0",
            "combat: wire.reach must be between 1 and 30, got 0",
        ]
    );
    let content = Content::load(&shipped_content_def()).unwrap();
    assert_eq!(content.combat().wire.work.0, 600 * 20);
    let engineers = content.unit(content.unit_id("engineers").unwrap());
    assert!(engineers.wires);
    assert!(!content.unit(content.unit_id("rifle_squad").unwrap()).wires);
}

#[test]
fn loaded_weapons_count_in_ticks() {
    let content = Content::load(&shipped_content_def()).unwrap();
    let rifle = content.weapon_of(content.unit_id("rifle_squad").unwrap());
    assert_eq!(rifle.id, "rifle");
    assert_eq!(rifle.interval.0, 50);
    assert_eq!(rifle.aim.0, 12);
    assert_eq!(content.combat().scan.0, 10);
    let sight = &content.combat().sight;
    assert_eq!(sight.of(GroundKind::Forest), crate::content::Sight::Short);
    assert_eq!(
        sight.of(GroundKind::Building),
        crate::content::Sight::Blocked
    );
    assert_eq!(sight.of(GroundKind::Rubble), crate::content::Sight::Clear);
    assert_eq!((sight.short, sight.see_out), (25.0, 10.0));
    assert_eq!(content.combat().muzzle_flash.0, 60);
}

#[test]
fn unit_nerve_and_cover_are_checked() {
    let mut def = TestContent::new().unit("mg_team", "foot").build();
    def.units[0].nerve = 0.0;
    def.units[0].cover = 31.0;
    assert_eq!(
        messages(&def),
        [
            "unit \"mg_team\": nerve must be between 0.1 and 10, got 0",
            "unit \"mg_team\": cover must be between 0 and 30, got 31",
        ]
    );
}

#[test]
fn morale_rates_are_checked() {
    let mut def = TestContent::new().build();
    def.behavior.morale.cascade.radius = -5.0;
    def.behavior.morale.calm = 1.5;
    def.behavior.morale.recovery = 11.0;
    assert_eq!(
        messages(&def),
        [
            "behavior: morale recovery must be between 0 and 10, got 11",
            "behavior: morale calm must be between 0 and 1, got 1.5",
            "behavior: cascade radius must be between 0 and 500, got -5",
        ]
    );
}

#[test]
fn morale_thresholds_are_in_order() {
    let mut def = TestContent::new().build();
    def.behavior.breaking.below = 0.5;
    assert_eq!(
        messages(&def),
        ["behavior: break (0.5) must be below fallBack (0.45)"]
    );
    let mut def = TestContent::new().build();
    def.behavior.rally = 0.4;
    assert_eq!(
        messages(&def),
        ["behavior: fallBack (0.45) must be below rally (0.4)"]
    );
    let mut def = TestContent::new().build();
    def.behavior.rally = 1.2;
    def.behavior.breaking.below = 0.0;
    assert_eq!(
        messages(&def),
        [
            "behavior: break must be above 0, got 0",
            "behavior: rally must be at most 1, got 1.2",
        ]
    );
}

#[test]
fn behavior_durations_are_checked() {
    let mut def = TestContent::new().build();
    def.behavior.rout.seconds = 0.0;
    def.behavior.rout.speed = 4.0;
    def.behavior.contact.memory = -1.0;
    assert_eq!(
        messages(&def),
        [
            "behavior: rout seconds must be at least one tick, got 0",
            "behavior: rout speed must be between 0.5 and 3, got 4",
            "behavior: contact memory must be zero or more, got -1",
        ]
    );
}

#[test]
fn suppression_thresholds_are_in_order() {
    let mut def = TestContent::new().build();
    def.combat.suppression.suppressed = 0.8;
    def.combat.suppression.prone_cover = 1.0;
    assert_eq!(
        messages(&def),
        [
            "combat: suppressed (0.8) must be below pinned (0.7), both in (0, 1]",
            "combat: proneCover must be between 0 and 0.9, got 1",
        ]
    );
}

#[test]
fn loaded_behavior_counts_in_ticks() {
    let content = Content::load(&shipped_content_def()).unwrap();
    let b = content.behavior();
    assert_eq!(b.rout_for.0, 240);
    assert_eq!(b.fall_back_for.0, 160);
    assert_eq!(b.contact_memory.0, 80);
    assert!((b.recovery - 0.03 / 20.0).abs() < 1e-7);
    let armor = content.unit(content.unit_id("apc").unwrap());
    assert!(!armor.garrison);
    assert!(armor.cover_search.abs() < 1e-6);
    assert!(content.combat().pinned(0.7));
    assert!(!content.combat().pinned(0.69));
}

#[test]
fn capture_values_are_checked() {
    let mut def = TestContent::new().build();
    def.territory.capture.seconds = 0.0;
    def.territory.capture.soldiers = 101;
    def.territory.capture.outnumber = 0.5;
    def.territory.capture.decay = 2.0;
    assert_eq!(
        messages(&def),
        [
            "territory: capture seconds must be between 1 and 600, got 0",
            "territory: capture soldiers must be between 1 and 100, got 101",
            "territory: capture outnumber must be between 1 and 10, got 0.5",
            "territory: capture decay must be between 0 and 1, got 2",
        ]
    );
}

#[test]
fn establish_supply_and_momentum_are_checked() {
    let mut def = TestContent::new().build();
    def.territory.establish = -5.0;
    def.territory.supply.cut = 12.0;
    def.territory.supply.supplied = Scalar::NAN;
    def.territory.momentum.taken = 2.0;
    def.territory.momentum.retaken = -0.1;
    def.territory.momentum.decay = 1.5;
    def.territory.momentum.wave_speedup = 11.0;
    assert_eq!(
        messages(&def),
        [
            "territory: establish must be between 0 and 600, got -5",
            "territory: supply supplied must be between 0 and 10, got NaN",
            "territory: supply cut must be between 0 and 10, got 12",
            "territory: momentum taken must be between 0 and 1, got 2",
            "territory: momentum retaken must be between 0 and 1, got -0.1",
            "territory: momentum decay must be between 0 and 1, got 1.5",
            "territory: momentum waveSpeedup must be between 0 and 10, got 11",
        ]
    );
}

#[test]
fn loaded_territory_counts_in_ticks() {
    let content = Content::load(&shipped_content_def()).unwrap();
    let t = content.territory();
    assert_eq!(t.establish.0, 1200);
    assert_eq!(t.capture_soldiers, 4);
    assert!((t.capture_rate - 1.0 / 400.0).abs() < 1e-7);
    assert!((t.capture_decay - 0.05 / 20.0).abs() < 1e-7);
    assert!((t.momentum_decay - 0.002 / 20.0).abs() < 1e-9);
    assert!((t.supplied - 1.5).abs() < 1e-6);
}

#[test]
fn a_trench_stops_small_arms_far_better_than_shells_and_other_ground_stops_all_alike() {
    use crate::content::Calibre;
    use crate::map::GroundKind;
    let content = crate::testing::shipped_content();
    let rules = content.combat();
    let trench = |c| rules.cover(GroundKind::Trench, c);
    assert!(trench(Calibre::Small) > trench(Calibre::Heavy));
    assert!(trench(Calibre::Heavy) > trench(Calibre::Explosive));
    assert!(trench(Calibre::Small) > rules.cover(GroundKind::Sandbags, Calibre::Small));
    for kind in GroundKind::ALL
        .into_iter()
        .filter(|&k| k != GroundKind::Trench)
    {
        let small = rules.cover(kind, Calibre::Small);
        for c in Calibre::ALL {
            assert!(
                (rules.cover(kind, c) - small).abs() < 1e-6,
                "{}",
                kind.name()
            );
        }
    }
    let trench = content.structure(content.structure_id("trench").unwrap());
    assert!(trench.channel().is_some());
    assert!(rules.blast_cover(GroundKind::Trench).abs() < 1e-6);
}

#[test]
fn soldiers_stand_behind_sandbags_and_in_a_trench_and_only_a_line_has_a_behind() {
    use crate::content::{Stand, StandDef, StructureEffectDef};
    let content = crate::testing::shipped_content();
    let stand = |id| content.structure(content.structure_id(id).unwrap()).stand();
    assert!(matches!(stand("sandbags"), Some(Stand::Behind { .. })));
    assert_eq!(stand("trench"), Some(Stand::In));
    let mut def = TestContent::new().build();
    for s in &mut def.structures {
        if let StructureEffectDef::Ground { stand, .. } = &mut s.effect {
            *stand = StandDef::Behind { distance: 2.0 };
        }
    }
    let problems = messages(&def);
    assert!(
        problems.contains(
            &"structure \"sandbags\": stand distance must be between 0 and 0.9, got 2".to_owned()
        ),
        "{problems:?}"
    );
    assert!(
        problems.contains(
            &"structure \"artillery_gun\": only a line has a side to stand behind (stand)"
                .to_owned()
        ),
        "{problems:?}"
    );
}
