//! Checks of `abilities.json`, and the timelines it compiles to.

use super::*;
use crate::content::defs::{AbilityDef, AbilityLook, ImpactPlace, StepDef, TargetDef};
use crate::content::{Action, Beat};
use crate::core::clock::Duration;

fn impact(place: ImpactPlace) -> StepDef {
    StepDef::Impact {
        place,
        only: crate::content::Quarry::Any,
        spread: 0.0,
        radius: 5.0,
        damage: 80.0,
        suppression: 0.8,
        structure_damage: 40.0,
    }
}

/// The content with one ability, `test`, on an area of 20 m with these steps.
fn with(steps: Vec<StepDef>) -> ContentDef {
    let mut def = TestContent::new().build();
    for d in &mut def.doctrines {
        d.support.bombard = None;
        d.support.air_strike = None;
        d.support.drone = None;
    }
    def.abilities = vec![AbilityDef {
        id: "test".into(),
        name: "Test".into(),
        cost: 2,
        cooldown: 30.0,
        target: TargetDef::Area { radius: 20.0 },
        look: AbilityLook::Shells,
        assets: None,
        approach: crate::content::ApproachDef::None,
        carrier: None,
        steps,
    }];
    def
}

#[test]
fn the_shipped_abilities_parse_and_compile() {
    let content = Content::load(&shipped_content_def()).expect("abilities.json is valid");
    let barrage = content.ability(content.ability_id("artillery_barrage").unwrap());
    let ticks: Vec<u32> = barrage.timeline.iter().map(|b| b.at.0).collect();
    let expected: Vec<u32> = (0..16).map(|i| 160 + 8 * i).collect();
    assert_eq!(ticks, expected, "8.0, 8.4, … 14.0 s");
    assert_eq!(barrage.warning(), Duration(160));
    assert_eq!(barrage.cooldown, Duration(1300));
    let air = content.ability(content.ability_id("air_strike").unwrap());
    let along: Vec<(u16, u16)> = air
        .timeline
        .iter()
        .map(|b| match b.action {
            Action::Impact {
                place: ImpactPlace::Along,
                only: crate::content::Quarry::Any,
                spread: 0.0,
                index,
                of,
                ..
            } => (index, of),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(along, (0..16).map(|i| (i, 16)).collect::<Vec<_>>());
    let drone = content.ability(content.ability_id("recon_drone").unwrap());
    assert_eq!(
        drone.timeline,
        [Beat {
            at: Duration(80),
            action: Action::Reveal {
                radius: 100.0,
                lasts: Duration(400),
                only: crate::content::Quarry::Any,
            }
        }]
    );
}

#[test]
fn ability_ids_are_unique_and_names_not_empty() {
    let mut def = TestContent::new().build();
    let air = def.abilities[2].clone();
    def.abilities.push(air);
    def.abilities[1].name = " ".into();
    assert_eq!(
        messages(&def),
        [
            "ability \"recon_drone\": name is empty",
            "abilities[13]: id \"air_strike\" is used twice",
        ]
    );
}

#[test]
fn costs_cooldowns_and_targets_are_checked() {
    let mut def = TestContent::new().build();
    def.abilities[2].cost = 120;
    def.abilities[0].cooldown = 601.0;
    def.abilities[1].target = TargetDef::Area { radius: 0.0 };
    assert_eq!(
        messages(&def),
        [
            "ability \"artillery_barrage\": cooldown must be between 0 and 600, got 601",
            "ability \"recon_drone\": radius must be between 1 and 600, got 0",
            "ability \"air_strike\": cost must be between 0 and 99, got 120",
        ]
    );
    let mut def = TestContent::new().build();
    def.abilities[2].target = TargetDef::Line {
        length: 5.0,
        width: 60.0,
    };
    assert_eq!(
        messages(&def),
        [
            "ability \"air_strike\": length must be between 10 and 400, got 5",
            "ability \"air_strike\": width must be between 1 and 50, got 60",
        ]
    );
}

#[test]
fn the_shipped_abilities_come_from_their_buildings() {
    use crate::content::{AmmoDef, ApproachDef, ReachDef};
    let content = Content::load(&shipped_content_def()).unwrap();
    let assets = |id: &str| {
        let a = content.ability(content.ability_id(id).unwrap());
        let s = a.assets.as_ref().expect("assets");
        let names: Vec<&str> = s
            .structures
            .iter()
            .map(|&k| content.structure(k).id.as_str())
            .collect();
        (names, s.reach, s.ammo, a.approach, a.cost)
    };
    let (gun, reach, ammo, approach, cost) = assets("artillery_barrage");
    assert_eq!(gun, ["artillery_gun"]);
    assert!(matches!(reach, ReachDef::Within { .. }));
    assert_eq!(ammo, AmmoDef::Rounds { count: 5 });
    assert_eq!((approach, cost), (ApproachDef::Asset, 0));
    let (station, reach, ammo, ..) = assets("recon_drone");
    assert_eq!(station, ["drone_station"]);
    assert_eq!((reach, ammo), (ReachDef::Anywhere, AmmoDef::Unlimited));
    let (post, .., approach, _) = assets("air_strike");
    assert_eq!(post, ["air_control_post"]);
    assert!(matches!(approach, ApproachDef::AirEntry { .. }));
}

#[test]
fn assets_and_approaches_are_checked() {
    use crate::content::{AmmoDef, ApproachDef, AssetsDef, ReachDef};
    let mut def = TestContent::new().build();
    def.abilities[0].assets = Some(AssetsDef {
        structures: vec!["gun".into(), "trench".into(), "trench".into()],
        reach: ReachDef::Within { range: 5.0 },
        ammo: AmmoDef::Rounds { count: 0 },
    });
    def.abilities[1].assets = None;
    def.abilities[1].approach = ApproachDef::Asset;
    def.abilities[2].approach = ApproachDef::AirEntry { speed: 600.0 };
    def.abilities[2].assets.as_mut().unwrap().structures.clear();
    assert_eq!(
        messages(&def),
        [
            "ability \"artillery_barrage\": assets: structures[0]: unknown structure \"gun\"",
            "ability \"artillery_barrage\": assets: structures[2]: \"trench\" is listed twice",
            "ability \"artillery_barrage\": assets: reach range must be between 10 and 5000, got 5",
            "ability \"artillery_barrage\": assets: ammo count must be between 1 and 99, got 0",
            "ability \"recon_drone\": approach \"asset\" needs assets to come from",
            "ability \"air_strike\": assets: structures must name at least one structure",
            "ability \"air_strike\": approach speed must be between 10 and 500, got 600",
            "ability \"air_strike\": approach speed (600) must be the carrier's (120)",
        ]
    );
}

#[test]
fn steps_must_do_something() {
    let def = with(vec![StepDef::Delay { seconds: 3.0 }]);
    assert_eq!(messages(&def), ["ability \"test\": steps do nothing"]);
    let def = with(vec![]);
    assert_eq!(messages(&def), ["ability \"test\": steps do nothing"]);
}

#[test]
fn delays_and_repeats_are_checked() {
    let def = with(vec![
        StepDef::Delay { seconds: 61.0 },
        StepDef::Repeat {
            count: 0,
            interval: 0.01,
            step: Box::new(impact(ImpactPlace::Scatter)),
        },
    ]);
    assert_eq!(
        messages(&def),
        [
            "ability \"test\": steps[0]: seconds must be between 0 and 60, got 61",
            "ability \"test\": steps[1]: count must be between 1 and 50, got 0",
            "ability \"test\": steps[1]: interval must be between 0.05 and 10, got 0.01",
        ]
    );
}

#[test]
fn a_repeat_cant_hold_a_repeat() {
    let def = with(vec![StepDef::Repeat {
        count: 2,
        interval: 1.0,
        step: Box::new(StepDef::Repeat {
            count: 2,
            interval: 1.0,
            step: Box::new(impact(ImpactPlace::Center)),
        }),
    }]);
    assert_eq!(
        messages(&def),
        [
            "ability \"test\": steps[0]: a repeat can't hold a repeat",
            "ability \"test\": steps do nothing",
        ]
    );
}

#[test]
fn impacts_and_reveals_are_checked() {
    let def = with(vec![
        StepDef::Impact {
            place: ImpactPlace::Along,
            only: crate::content::Quarry::Vehicles,
            spread: 51.0,
            radius: 0.1,
            damage: 2001.0,
            suppression: 1.5,
            structure_damage: -1.0,
        },
        StepDef::Repeat {
            count: 2,
            interval: 1.0,
            step: Box::new(StepDef::Reveal {
                radius: 700.0,
                seconds: 0.0,
                only: crate::content::Quarry::Any,
            }),
        },
    ]);
    assert_eq!(
        messages(&def),
        [
            "ability \"test\": steps[0]: radius must be between 0.5 and 50, got 0.1",
            "ability \"test\": steps[0]: damage must be between 0 and 2000, got 2001",
            "ability \"test\": steps[0]: structureDamage must be between 0 and 2000, got -1",
            "ability \"test\": steps[0]: suppression must be between 0 and 1, got 1.5",
            "ability \"test\": steps[0]: spread must be between 0 and 50, got 51",
            "ability \"test\": steps[0]: \"along\" needs a line target",
            "ability \"test\": steps[0]: \"only\" needs place \"largest\"",
            "ability \"test\": steps[1].step: radius must be between 1 and 600, got 700",
            "ability \"test\": steps[1].step: seconds must be between 1 and 120, got 0",
        ]
    );
}

#[test]
fn a_timeline_lasts_at_most_120_seconds() {
    let def = with(vec![
        StepDef::Delay { seconds: 60.0 },
        StepDef::Delay { seconds: 60.0 },
        StepDef::Repeat {
            count: 2,
            interval: 10.0,
            step: Box::new(impact(ImpactPlace::Scatter)),
        },
    ]);
    assert_eq!(
        messages(&def),
        ["ability \"test\": its steps last 130 s, more than 120"]
    );
}

#[test]
fn steps_after_a_repeat_start_count_times_interval_after_it() {
    let steps = [
        StepDef::Repeat {
            count: 3,
            interval: 1.0,
            step: Box::new(impact(ImpactPlace::Center)),
        },
        StepDef::Reveal {
            radius: 10.0,
            seconds: 5.0,
            only: crate::content::Quarry::Any,
        },
    ];
    let beats = crate::content::compile(&steps, &[]);
    let at: Vec<u32> = beats.iter().map(|b| b.at.0).collect();
    assert_eq!(at, [0, 20, 40, 60]);
}

#[test]
fn bombard_needs_an_area_ability() {
    let mut def = TestContent::new().build();
    def.doctrines[0].support.bombard.as_mut().unwrap().ability = "air_strike".into();
    def.doctrines[0].support.bombard.as_mut().unwrap().min = 0;
    assert_eq!(
        messages(&def),
        [
            "doctrines[0]: support bombard: \"air_strike\" needs an area target",
            "doctrines[0]: support bombard min must be between 1 and 100, got 0",
        ]
    );
    def.doctrines[0].support.bombard.as_mut().unwrap().ability = "mortar".into();
    def.doctrines[0].support.bombard.as_mut().unwrap().min = 4;
    def.doctrines[0].support.bombard.as_mut().unwrap().clear = 6.0;
    assert_eq!(
        messages(&def),
        [
            "doctrines[0]: support bombard: no ability \"mortar\"",
            "doctrines[0]: support bombard clear must be between 0 and 5, got 6",
        ]
    );
}

#[test]
fn largest_needs_an_area_target() {
    let mut def = with(vec![impact(ImpactPlace::Largest)]);
    assert!(messages(&def).is_empty(), "{:?}", messages(&def));
    def.abilities[0].target = TargetDef::Line {
        length: 100.0,
        width: 10.0,
    };
    assert_eq!(
        messages(&def),
        ["ability \"test\": steps[0]: \"largest\" needs an area target"]
    );
}
