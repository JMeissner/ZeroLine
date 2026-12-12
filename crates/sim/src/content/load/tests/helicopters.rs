//! Checks of M22's content: lifts, takeoffs, drops, and aircraft that fire at the ground.

use super::messages;
use crate::content::defs::{
    AbilityDef, ApproachDef, CarrierDef, ContentDef, MobilityDef, StepDef, TargetDef,
};
use crate::content::{Action, Content};
use crate::core::clock::Duration;
use crate::testing::shipped_content_def;

/// The shipped content with its ability `id` changed.
fn with(id: &str, change: impl FnOnce(&mut AbilityDef)) -> ContentDef {
    let mut def = shipped_content_def();
    change(def.abilities.iter_mut().find(|a| a.id == id).unwrap());
    def
}

#[test]
fn the_shipped_helicopters_and_drop_compile() {
    let content = Content::load(&shipped_content_def()).expect("valid");
    let ability = |id: &str| content.ability(content.ability_id(id).unwrap());
    // Each beat of a lift comes at the end of its wait.
    let lift = &ability("airlift").timeline;
    assert_eq!(lift[0].at, Duration(80));
    assert_eq!(
        lift[0].action,
        Action::Pickup {
            waits: Duration(80)
        }
    );
    assert_eq!(lift[1].at, Duration(140));
    assert_eq!(
        lift[1].action,
        Action::SetDown {
            waits: Duration(60)
        }
    );
    let drop = &ability("paratroopers").timeline;
    assert_eq!(
        drop[0].action,
        Action::Drop {
            unit: content.unit_id("assault_squad").unwrap(),
            falls: Duration(140)
        }
    );
    let kind = |id: &str| {
        content
            .aircraft_kinds()
            .find(|(_, k)| k.id == id)
            .unwrap()
            .1
    };
    let cannon = content.weapon(kind("gunship").weapon.expect("armed"));
    assert!(cannon.targets.ground() && cannon.targets.air().is_none());
    // Every shipped squad on foot fits.
    let biggest = content
        .units()
        .filter(|(_, u)| u.radius < 1.0)
        .map(|(_, u)| u.squad_size)
        .max();
    assert!(kind("transport_helicopter").seats >= biggest.unwrap());
}

#[test]
fn a_lift_is_a_pickup_then_a_set_down() {
    let backwards = with("airlift", |a| a.steps.reverse());
    assert_eq!(
        messages(&backwards),
        ["ability \"airlift\": a lift is a pickup, then a setDown"]
    );
    let patrol = with("gunship", |a| {
        a.steps.push(StepDef::Pickup { seconds: 2.0 });
    });
    assert_eq!(
        messages(&patrol),
        ["ability \"gunship\": a pickup and a setDown need a lift target"]
    );
    let repeated = with("airlift", |a| {
        a.steps[0] = StepDef::Repeat {
            count: 2,
            interval: 1.0,
            step: Box::new(StepDef::Pickup { seconds: 2.0 }),
        };
    });
    assert!(
        messages(&repeated).contains(
            &"ability \"airlift\": steps[0]: a repeat can't hold a pickup, a setDown or a drop"
                .to_owned()
        )
    );
}

#[test]
fn a_lift_needs_one_helicopter_with_seats() {
    let mut def = with("airlift", |a| a.carrier.as_mut().unwrap().count = 2);
    let kind = def.air.aircraft.iter_mut();
    kind.filter(|k| k.id == "transport_helicopter")
        .for_each(|k| k.seats = 0);
    assert_eq!(
        messages(&def),
        [
            "ability \"airlift\": a lift needs a helicopter with seats",
            "ability \"airlift\": a lift flies one helicopter",
        ]
    );
}

#[test]
fn only_a_helicopter_takes_off_and_only_from_an_asset() {
    let flown = with("gunship", |a| a.approach = ApproachDef::Asset);
    assert_eq!(
        messages(&flown),
        ["ability \"gunship\": a helicopter takes off from its asset, and nothing else does"]
    );
    let nowhere = with("gunship", |a| a.assets = None);
    assert_eq!(
        messages(&nowhere),
        ["ability \"gunship\": approach \"takeoff\" needs assets to take off from"]
    );
    let slow = with("gunship", |a| {
        a.approach = ApproachDef::Takeoff { speed: 50.0 }
    });
    assert_eq!(
        messages(&slow),
        ["ability \"gunship\": approach speed (50) must be the carrier's (70)"]
    );
    let bomber = with("gunship", |a| {
        a.steps = vec![StepDef::Delay { seconds: 1.0 }, a.steps[0].clone()];
        a.target = TargetDef::Area { radius: 50.0 };
        a.steps[1] = StepDef::Reveal {
            radius: 50.0,
            seconds: 5.0,
            only: crate::content::Quarry::Any,
        };
    });
    assert_eq!(
        messages(&bomber),
        ["ability \"gunship\": a helicopter patrols or lifts a squad"]
    );
}

#[test]
fn a_drop_needs_a_plane_and_soldiers_on_foot() {
    let unit = |id: &str| {
        let id = id.to_owned();
        with("paratroopers", move |a| {
            a.steps[1] = StepDef::Drop {
                unit: id,
                seconds: 5.0,
            };
        })
    };
    assert_eq!(
        messages(&unit("tank")),
        ["ability \"paratroopers\": steps[1]: \"tank\" can't jump: only soldiers on foot can"]
    );
    assert_eq!(
        messages(&unit("marines")),
        ["ability \"paratroopers\": steps[1]: unknown unit \"marines\""]
    );
    assert_eq!(messages(&unit("rifle_squad")), Vec::<String>::new());
    let mut still = unit("rifle_squad");
    still.units[0].mobility = MobilityDef::Emplaced {
        arc: 90.0,
        shield: 0.5,
    };
    assert!(messages(&still).iter().any(|m| m.contains("can't jump")));
    let missile = with("paratroopers", |a| {
        a.approach = ApproachDef::AirEntry { speed: 70.0 };
        a.carrier = Some(CarrierDef {
            aircraft: "cruise_missile".into(),
            count: 1,
        });
    });
    assert_eq!(
        messages(&missile),
        ["ability \"paratroopers\": steps[1]: a drop needs a plane to jump from"]
    );
}
