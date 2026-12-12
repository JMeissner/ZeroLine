//! Checks of M18's content: `air.json`, a weapon's reach into the air, an ability's carrier;
//! and M19's: a weapon's cued range and a structure's radar.

use super::messages;
use crate::content::defs::{
    Accuracy, AirFireDef, ApproachDef, CarrierDef, ContentDef, CrashDef, CuedDef, RadarDef,
    TargetsDef, WeaponDef,
};
use crate::content::{Content, Targets};
use crate::testing::{TestContent, shipped_content_def};

fn weapon<'a>(def: &'a mut ContentDef, id: &str) -> &'a mut WeaponDef {
    def.weapons
        .iter_mut()
        .find(|w| w.id == id)
        .expect("shipped")
}

fn fire() -> AirFireDef {
    AirFireDef {
        range: 800.0,
        ceiling: 1000.0,
        tracking: 60.0,
        accuracy: Accuracy {
            near: 0.5,
            far: 0.2,
        },
        damage: 40.0,
        cued: None,
    }
}

#[test]
fn the_shipped_air_strike_and_drone_have_carriers() {
    let content = Content::load(&shipped_content_def()).expect("valid");
    for (ability, aircraft) in [("air_strike", "bomber_jet"), ("recon_drone", "recon_drone")] {
        let a = content.ability(content.ability_id(ability).unwrap());
        let c = a.carrier.expect("a carrier");
        assert_eq!(content.aircraft(c.aircraft).id, aircraft);
        assert_eq!(c.count, 1);
    }
    let barrage = content.ability(content.ability_id("artillery_barrage").unwrap());
    assert_eq!(barrage.carrier, None, "shells can't be shot down");
}

#[test]
fn a_weapon_reaches_the_air_only_with_an_air_block() {
    let mut def = TestContent::new().build();
    weapon(&mut def, "rifle").air = Some(fire());
    weapon(&mut def, "carbine").targets = TargetsDef::Both;
    assert_eq!(
        messages(&def),
        [
            "weapon \"rifle\": an air block needs targets \"air\" or \"both\"",
            "weapon \"carbine\": a weapon that targets the air needs an air block",
        ]
    );
}

#[test]
fn an_air_block_is_checked() {
    let mut def = TestContent::new().build();
    let mg = weapon(&mut def, "mg");
    mg.targets = TargetsDef::Air;
    mg.air = Some(AirFireDef {
        range: 0.0,
        tracking: 0.0,
        accuracy: Accuracy {
            near: 0.1,
            far: 0.3,
        },
        ..fire()
    });
    assert_eq!(
        messages(&def),
        [
            "weapon \"mg\": air range must be between 10 and 50000, got 0",
            "weapon \"mg\": air tracking must be between 1 and 2000, got 0",
            "weapon \"mg\": air accuracy far (0.3) is above near (0.1)",
        ]
    );
    let mut def = TestContent::new().build();
    let mg = weapon(&mut def, "mg");
    mg.targets = TargetsDef::Both;
    mg.air = Some(fire());
    let content = Content::load(&def).expect("valid");
    let (_, mg) = content.weapons().find(|(_, w)| w.id == "mg").unwrap();
    assert!(matches!(mg.targets, Targets::Both(a) if (a.ceiling - 1000.0).abs() < 1e-3));
    assert!(mg.targets.ground());
}

#[test]
fn aircraft_are_checked() {
    let mut def = TestContent::new().build();
    let bomber = &mut def.air.aircraft[0];
    bomber.speed = 0.0;
    bomber.crash = Some(CrashDef {
        radius: 0.0,
        damage: 10.0,
        suppression: 2.0,
    });
    def.air.aircraft[1].id = "bomber_jet".into();
    def.air.fall = 0.0;
    assert_eq!(
        messages(&def),
        [
            "air: fall must be between 0.5 and 30, got 0",
            "aircraft \"bomber_jet\": speed must be between 5 and 500, got 0",
            "aircraft \"bomber_jet\": crash radius must be between 0.5 and 50, got 0",
            "aircraft \"bomber_jet\": crash suppression must be between 0 and 1, got 2",
            "aircraft \"bomber_jet\": id is used twice",
            "ability \"recon_drone\": carrier: unknown aircraft \"recon_drone\"",
            "ability \"air_strike\": approach speed (120) must be the carrier's (0)",
            "ability \"dumb_bomb\": approach speed (120) must be the carrier's (0)",
            "ability \"guided_bomb\": approach speed (120) must be the carrier's (0)",
        ]
    );
}

#[test]
fn a_carrier_needs_a_known_aircraft_and_a_way_in() {
    let mut def = TestContent::new().build();
    let barrage = def
        .abilities
        .iter_mut()
        .find(|a| a.id == "artillery_barrage")
        .unwrap();
    barrage.approach = ApproachDef::None;
    barrage.carrier = Some(CarrierDef {
        aircraft: "zeppelin".into(),
        count: 5,
    });
    let strike = def
        .abilities
        .iter_mut()
        .find(|a| a.id == "air_strike")
        .unwrap();
    strike.carrier.as_mut().unwrap().count = 2;
    let content_ok = messages(&def);
    assert_eq!(
        content_ok,
        [
            "ability \"artillery_barrage\": carrier count must be between 1 and 4, got 5",
            "ability \"artillery_barrage\": carrier: unknown aircraft \"zeppelin\"",
        ]
    );
    let barrage = def
        .abilities
        .iter_mut()
        .find(|a| a.id == "artillery_barrage")
        .unwrap();
    barrage.carrier = Some(CarrierDef {
        aircraft: "bomber_jet".into(),
        count: 1,
    });
    assert_eq!(
        messages(&def),
        ["ability \"artillery_barrage\": a carrier needs an airEntry, asset or takeoff approach"]
    );
}

#[test]
fn a_cued_range_reaches_past_the_range() {
    let mut def = TestContent::new().build();
    let mg = weapon(&mut def, "mg");
    mg.targets = TargetsDef::Air;
    mg.air = Some(AirFireDef {
        cued: Some(CuedDef { range: 500.0 }),
        ..fire()
    });
    assert_eq!(
        messages(&def),
        ["weapon \"mg\": air cued range (500) must be above its range (800)"]
    );
    let mg = weapon(&mut def, "mg");
    mg.air = Some(AirFireDef {
        cued: Some(CuedDef { range: 4000.0 }),
        ..fire()
    });
    let content = Content::load(&def).expect("valid");
    let (_, mg) = content.weapons().find(|(_, w)| w.id == "mg").unwrap();
    assert_eq!(mg.targets.air().and_then(|a| a.cued), Some(4000.0));
}

#[test]
fn a_radar_is_checked() {
    let mut def = TestContent::new().build();
    let post = def
        .structures
        .iter_mut()
        .find(|s| s.id == "observation_post")
        .expect("shipped");
    post.radar = Some(RadarDef { range: 0.0 });
    assert_eq!(
        messages(&def),
        ["structure \"observation_post\": radar range must be between 10 and 50000, got 0"]
    );
    let content = Content::load(&shipped_content_def()).expect("valid");
    let (_, radar) = content
        .structures()
        .find(|(_, s)| s.id == "air_search_radar")
        .expect("shipped");
    assert!(radar.radar.is_some_and(|r| r > 1000.0));
}
