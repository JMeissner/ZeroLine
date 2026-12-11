//! Abilities cast from assets on the map (plan M15), through the full pipeline: guns take
//! turns, a destroyed post takes its air strikes with it, two stations send two drones, and a
//! plane's bombs fall when it arrives from its air entry.

use super::{TICKS_PER_SECOND, cast, open, point, reasons, road};
use crate::abilities::Origin;
use crate::core::math::vec2;
use crate::forces::Side;
use crate::orders::Target;
use crate::testing::{TestWorld, step};
use crate::world::World;

/// The defender's standing structures of `id`, in slot order.
fn assets(w: &World, id: &str) -> Vec<crate::core::ids::StructureId> {
    let def = w.content.structure_id(id).unwrap();
    w.map
        .structures()
        .iter()
        .filter(|(_, s)| s.def == def && s.side == Side::Defender)
        .map(|(id, _)| id)
        .collect()
}

#[test]
fn two_guns_take_turns() {
    let mut w = open(1)
        .structure("artillery_gun", Side::Defender, 0, 30)
        .build();
    let guns = assets(&w, "artillery_gun");
    assert_eq!(guns.len(), 2);
    // Both full: the nearer one fires first. The target is nearer the second (y = 60 m).
    let near_second = cast(&w, "artillery_barrage", point(vec2(20.0, 70.0)));
    assert_eq!(
        reasons(&step(&mut w, std::slice::from_ref(&near_second))),
        Vec::<String>::new()
    );
    assert_eq!(
        w.abilities
            .asset(guns[1], w.content.ability_id("artillery_barrage").unwrap())
            .fired,
        1
    );
    assert_eq!(
        w.abilities
            .asset(guns[0], w.content.ability_id("artillery_barrage").unwrap())
            .fired,
        0
    );
    // Now the first has more ammo left: it fires, wherever the target is.
    assert_eq!(
        reasons(&step(&mut w, std::slice::from_ref(&near_second))),
        Vec::<String>::new()
    );
    assert_eq!(
        w.abilities
            .asset(guns[0], w.content.ability_id("artillery_barrage").unwrap())
            .fired,
        1
    );
    // Both reloading.
    assert_eq!(
        reasons(&step(&mut w, std::slice::from_ref(&near_second))),
        ["Artillery gun ready in 1:05"]
    );
}

#[test]
fn two_casts_in_one_tick_take_two_guns() {
    let mut w = open(1)
        .structure("artillery_gun", Side::Defender, 0, 30)
        .build();
    let a = cast(&w, "artillery_barrage", point(vec2(100.0, 20.0)));
    let b = cast(&w, "artillery_barrage", point(vec2(120.0, 60.0)));
    let c = cast(&w, "artillery_barrage", point(vec2(140.0, 40.0)));
    let out = step(&mut w, &[a, b, c]);
    assert_eq!(reasons(&out), ["Artillery gun ready in 1:05"]);
    assert_eq!(w.abilities.strikes().count(), 2);
    for gun in assets(&w, "artillery_gun") {
        assert_eq!(
            w.abilities
                .asset(gun, w.content.ability_id("artillery_barrage").unwrap())
                .fired,
            1
        );
    }
    // Each barrage comes from its own gun.
    let origins: Vec<Origin> = w.abilities.strikes().map(|(_, s)| s.origin).collect();
    assert_ne!(origins[0], origins[1]);
}

#[test]
fn a_gun_reaches_only_its_range() {
    let mut w = TestWorld::shipped()
        .map(road())
        .abilities(Side::Defender, &["artillery_barrage"], (0, 10.0, 0))
        .build();
    let barrage = cast(&w, "artillery_barrage", point(vec2(190.0, 40.0)));
    assert_eq!(
        reasons(&step(&mut w, std::slice::from_ref(&barrage))),
        ["Build an Artillery gun first"]
    );
    let mut w = TestWorld::shipped()
        .map(road())
        .abilities(Side::Defender, &["artillery_barrage"], (0, 10.0, 0))
        .structure("artillery_gun", Side::Defender, 0, 0)
        .tune(|def| {
            let gun = def
                .abilities
                .iter_mut()
                .find(|a| a.id == "artillery_barrage")
                .unwrap();
            gun.assets.as_mut().unwrap().reach = crate::content::ReachDef::Within { range: 100.0 };
        })
        .build();
    assert_eq!(
        reasons(&step(&mut w, std::slice::from_ref(&barrage))),
        ["Out of range of your Artillery guns"]
    );
    let near = cast(&w, "artillery_barrage", point(vec2(60.0, 40.0)));
    assert_eq!(reasons(&step(&mut w, &[near])), Vec::<String>::new());
}

#[test]
fn a_destroyed_post_stops_air_strikes() {
    let mut w = open(1).build();
    let strike = cast(
        &w,
        "air_strike",
        Target::Line {
            from: vec2(100.0, 40.0),
            toward: vec2(150.0, 40.0),
        },
    );
    assert_eq!(
        reasons(&step(&mut w, std::slice::from_ref(&strike))),
        Vec::<String>::new()
    );
    // The post goes (a blast, an engineer's charge: here, by hand).
    let post = assets(&w, "air_control_post")[0];
    let mut clears = crate::core::events::EventQueue::default();
    clears.push(crate::core::events::Clear { structure: post });
    crate::map::build(
        &mut w.map,
        &w.content,
        &crate::core::events::EventQueue::default(),
        &clears,
        &crate::core::events::EventQueue::default(),
        &crate::core::events::EventQueue::default(),
        &mut crate::core::events::EventQueue::default(),
    );
    w.clock.0 += 90 * TICKS_PER_SECOND;
    assert_eq!(
        reasons(&step(&mut w, std::slice::from_ref(&strike))),
        ["Build an Air control post first"]
    );
    // What it had done is forgotten with it.
    assert_eq!(w.abilities.asset_uses().count(), 0);
}

#[test]
fn two_stations_send_two_drones_in_a_row() {
    let mut w = open(1)
        .structure("drone_station", Side::Defender, 4, 30)
        .build();
    let drone = |x| cast(&w, "recon_drone", point(vec2(x, 40.0)));
    let (a, b, c) = (drone(100.0), drone(150.0), drone(180.0));
    assert_eq!(reasons(&step(&mut w, &[a])), Vec::<String>::new());
    assert_eq!(reasons(&step(&mut w, &[b])), Vec::<String>::new());
    assert_eq!(
        reasons(&step(&mut w, &[c])),
        ["Drone station ready in 0:30"]
    );
    // Each drone leaves from its own station.
    let from: Vec<_> = w
        .abilities
        .strikes()
        .map(|(_, s)| match s.origin {
            Origin::From { at } => at,
            Origin::Overhead => panic!("a drone comes from its station"),
        })
        .collect();
    assert_eq!(from.len(), 2);
    assert_ne!(from[0], from[1]);
}

#[test]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a flight of seconds
#[allow(clippy::cast_precision_loss)]
fn the_planes_bombs_fall_when_it_arrives() {
    let mut w = open(1).build();
    let id = w.content.ability_id("air_strike").unwrap();
    let ability = w.content.ability(id).clone();
    let crate::content::ApproachDef::AirEntry { speed } = ability.approach else {
        panic!("the air strike flies in");
    };
    // 150 m from *West air* (0, 40) to the run's start.
    let strike = cast(
        &w,
        "air_strike",
        Target::Line {
            from: vec2(150.0, 40.0),
            toward: vec2(180.0, 40.0),
        },
    );
    step(&mut w, &[strike]);
    let (_, s) = w.abilities.strikes().next().unwrap();
    assert_eq!(
        s.origin,
        Origin::From {
            at: vec2(0.0, 40.0)
        }
    );
    let flight = (150.0 / speed * TICKS_PER_SECOND as f32).ceil() as u32;
    assert_eq!(s.start(&ability).0, s.cast.0 + flight);
    assert_eq!(
        s.flight_path(&ability),
        Some([vec2(0.0, 40.0), vec2(150.0, 40.0), vec2(250.0, 40.0)])
    );
    let cast_at = s.cast.0;
    let first = cast_at + flight + ability.warning().0;
    let mut blasts = Vec::new();
    while w.clock.0 <= first + 2 {
        let out = step(&mut w, &[]);
        if out
            .events
            .iter()
            .any(|e| matches!(e, crate::output::PresentationEvent::Explosion { .. }))
        {
            blasts.push(w.clock.0 - 1);
        }
    }
    assert_eq!(blasts.first(), Some(&first));
}
