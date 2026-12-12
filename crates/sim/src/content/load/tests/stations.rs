//! Checks of M21's content: patrols, loiters and their dives, vehicles-only reveals, and an
//! aircraft's weapon.

use super::messages;
use crate::content::defs::{
    AbilityDef, AbilityLook, ApproachDef, CarrierDef, ContentDef, ImpactPlace, Quarry, StepDef,
    TargetDef,
};
use crate::content::{Action, Content};
use crate::core::clock::Duration;
use crate::testing::{TestContent, shipped_content_def};

fn dive() -> StepDef {
    StepDef::Impact {
        place: ImpactPlace::Dive,
        only: Quarry::Any,
        spread: 0.0,
        radius: 3.0,
        damage: 500.0,
        suppression: 0.5,
        structure_damage: 0.0,
    }
}

/// The content with one more ability, `test`: an area of 50 m flown by `carrier` from the
/// air entry (at its speed), with these steps.
fn with(carrier: Option<&str>, steps: Vec<StepDef>) -> ContentDef {
    let mut def = TestContent::new().build();
    let speed = carrier.map(|c| def.air.aircraft.iter().find(|k| k.id == c).unwrap().speed);
    def.abilities.push(AbilityDef {
        id: "test".into(),
        name: "Test".into(),
        cost: 0,
        cooldown: 30.0,
        target: TargetDef::Area { radius: 50.0 },
        look: AbilityLook::Loiter,
        assets: None,
        approach: speed.map_or(ApproachDef::None, |speed| ApproachDef::AirEntry { speed }),
        carrier: carrier.map(|c| CarrierDef {
            aircraft: c.into(),
            count: 1,
        }),
        steps,
    });
    def
}

#[test]
fn the_shipped_watchers_compile() {
    let content = Content::load(&shipped_content_def()).expect("valid");
    let ability = |id: &str| content.ability(content.ability_id(id).unwrap());
    let munition = ability("loitering_munition");
    let loiter = munition.loiter().expect("it loiters");
    // The dive's impact comes the loiter's 30 s after it, at the latest.
    assert_eq!(
        munition.timeline[loiter + 1].at,
        munition.timeline[loiter].at + Duration(600)
    );
    let station = ability("fighter_cover").station().expect("a station");
    assert_eq!((station.radius, station.lasts), (300.0, Duration(1200)));
    assert!(ability("fighter_cover").patrols());
    let sweep = ability("armor_radar_sweep");
    assert!(sweep.carrier.is_none());
    assert!(matches!(
        sweep.timeline[0].action,
        Action::Reveal {
            only: Quarry::Vehicles,
            ..
        }
    ));
    let fighter = content
        .aircraft_kinds()
        .find(|(_, k)| k.id == "fighter")
        .unwrap()
        .1;
    let aam = content.weapon(fighter.weapon.expect("armed"));
    assert_eq!(aam.id, "aam");
}

#[test]
fn a_patrol_needs_an_armed_carrier() {
    let patrol = vec![StepDef::Patrol { seconds: 30.0 }];
    assert_eq!(
        messages(&with(Some("fighter"), patrol.clone())),
        Vec::<String>::new()
    );
    assert_eq!(
        messages(&with(Some("bomber_jet"), patrol.clone())),
        ["ability \"test\": a patrol needs a carrier whose aircraft has a weapon"]
    );
    assert_eq!(
        messages(&with(None, patrol)),
        ["ability \"test\": a patrol needs a carrier whose aircraft has a weapon"]
    );
}

#[test]
fn a_loiter_needs_a_carrier_comes_once_and_never_in_a_repeat() {
    let ok = vec![StepDef::Loiter { seconds: 20.0 }, dive()];
    assert_eq!(
        messages(&with(Some("loitering_munition"), ok.clone())),
        Vec::<String>::new()
    );
    assert_eq!(
        messages(&with(None, ok)),
        ["ability \"test\": a loiter needs a carrier"]
    );
    let twice = vec![
        StepDef::Loiter { seconds: 20.0 },
        StepDef::Loiter { seconds: 0.0 },
        dive(),
    ];
    assert_eq!(
        messages(&with(Some("loitering_munition"), twice)),
        [
            "ability \"test\": steps[1]: an ability loiters at most once",
            "ability \"test\": steps[1]: seconds must be between 1 and 120, got 0",
        ]
    );
    let repeated = vec![
        StepDef::Repeat {
            count: 2,
            interval: 1.0,
            step: Box::new(StepDef::Loiter { seconds: 5.0 }),
        },
        dive(),
    ];
    assert_eq!(
        messages(&with(Some("loitering_munition"), repeated)),
        [
            "ability \"test\": steps[0]: a repeat can't hold a loiter",
            "ability \"test\": steps[1]: \"dive\" needs a loiter before it",
        ]
    );
}

#[test]
fn a_dive_needs_a_loiter_before_it_and_a_loiter_alone_does_nothing() {
    let early = vec![dive(), StepDef::Loiter { seconds: 20.0 }];
    assert_eq!(
        messages(&with(Some("loitering_munition"), early)),
        ["ability \"test\": steps[0]: \"dive\" needs a loiter before it"]
    );
    let alone = vec![StepDef::Loiter { seconds: 20.0 }];
    assert_eq!(
        messages(&with(Some("loitering_munition"), alone)),
        ["ability \"test\": steps do nothing"]
    );
}

#[test]
fn a_patrol_and_a_loiter_need_an_area() {
    let mut def = with(
        Some("loitering_munition"),
        vec![StepDef::Loiter { seconds: 20.0 }, dive()],
    );
    def.abilities.last_mut().unwrap().target = TargetDef::Line {
        length: 100.0,
        width: 10.0,
    };
    assert_eq!(
        messages(&def),
        ["ability \"test\": steps[0]: a loiter needs an area target"]
    );
    let mut def = with(Some("fighter"), vec![StepDef::Patrol { seconds: 20.0 }]);
    def.abilities.last_mut().unwrap().target = TargetDef::Line {
        length: 100.0,
        width: 10.0,
    };
    assert_eq!(
        messages(&def),
        ["ability \"test\": steps[0]: a patrol needs an area target"]
    );
}

#[test]
fn an_aircrafts_weapon_must_exist_and_fire_straight() {
    let mut def = TestContent::new().build();
    let kind = def
        .air
        .aircraft
        .iter_mut()
        .find(|k| k.id == "bomber_jet")
        .unwrap();
    kind.weapon = Some("mortar".into());
    let kind = def
        .air
        .aircraft
        .iter_mut()
        .find(|k| k.id == "attack_jet")
        .unwrap();
    kind.weapon = Some("death_ray".into());
    let expected = [
        "aircraft \"bomber_jet\": weapon: \"mortar\" lobs or fires in salvos: an aircraft's must fire straight",
        "aircraft \"attack_jet\": weapon: unknown weapon \"death_ray\"",
    ];
    assert_eq!(messages(&def), expected);
}
