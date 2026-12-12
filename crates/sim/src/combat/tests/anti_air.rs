//! Fire at aircraft (plan M18): what reaches them, what's tracked, air before ground.

use super::*;
use crate::air::{Aircraft, Flight};
use crate::content::defs::AircraftDef;
use crate::core::clock::Tick;
use crate::core::events::AirHit;
use crate::core::ids::{AircraftDefId, AircraftId, StrikeId};

/// A low, slow kind (a helicopter, before M22 has one).
fn low() -> AircraftDef {
    AircraftDef {
        id: "test_helicopter".into(),
        name: "Helicopter".into(),
        speed: 40.0,
        altitude: 100.0,
        health: 400.0,
        airframe: crate::content::AirframeDef::Plane,
        crash: None,
        weapon: None,
        seats: 0,
    }
}

/// `unit` of the defender at (20, 80) m, an attacker rifle squad 60 m east, on an open map
/// 300 × 160 m.
fn world(unit: &str) -> World {
    TestWorld::shipped()
        .map(TestMap::open(150, 80))
        .tune(|c| c.air.aircraft.push(low()))
        .squad(unit, Side::Defender, SquadOrder::Hold, &[vec2(20.0, 80.0)])
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &line(80.0, 10),
        )
        .build()
}

/// An attacker aircraft of `kind` hanging at `at` (nothing moves it here: `fire` alone
/// runs), and what the defender tracks updated.
fn aircraft(w: &mut World, kind: &str, at: Vec2) -> AircraftId {
    let (def, k) = w
        .content
        .aircraft_kinds()
        .find(|(_, k)| k.id == kind)
        .map(|(id, k)| (id, k.health))
        .unwrap();
    let id = w.air.insert_for_test(Aircraft {
        side: Side::Attacker,
        def: AircraftDefId(def.0),
        strike: StrikeId::default(),
        carrier: 0,
        health: k,
        pos: at,
        heading: 0.0,
        flight: Flight::downed(Tick(0), at, 0.0, 0.0),
        duty: crate::air::Duty::Carry,
        cargo: crate::air::Cargo::Empty,
    });
    // Not falling: AA won't fire at a falling one.
    w.air.get_mut_for_test(id).unwrap().flight = Flight::Orbit {
        home: at,
        center: at,
        radius: 1.0,
        launched: Tick(0),
        arrive: Tick(0),
        leave: Tick(u32::MAX),
        speed: 1.0,
    };
    track(w);
    id
}

fn track(w: &mut World) {
    crate::vision::track(
        &mut w.vision,
        &w.air,
        &w.map,
        &w.forces.squads,
        &w.rosters,
        &w.content,
        &mut w.events.out,
    );
}

/// `ticks` ticks of `fire` alone: the defender's hits on the ground, its hits on aircraft,
/// and its shots at aircraft.
fn fire_for(w: &mut World, ticks: u32) -> (Vec<Hit>, Vec<AirHit>, usize) {
    let (mut ground, mut air, mut shots) = (Vec::new(), Vec::new(), 0);
    for _ in 0..ticks {
        let (hits, events) = fire_once(w);
        let attackers = |h: &Hit| {
            w.forces
                .agents
                .get(h.target)
                .and_then(|a| w.forces.squads.get(a.squad))
                .is_some_and(|s| s.side == Side::Attacker)
        };
        ground.extend(hits.into_iter().filter(attackers));
        air.extend(w.events.air_hits.drain());
        shots += events
            .iter()
            .filter(|e| matches!(e, PresentationEvent::AirShot { .. }))
            .count();
        w.clock = Tick(w.clock.0 + 1);
    }
    (ground, air, shots)
}

#[test]
fn an_aa_team_fires_at_a_tracked_drone_and_never_at_the_ground() {
    let mut w = world("aa_team");
    let (ground, _, shots) = fire_for(&mut w, 20 * 20);
    assert_eq!(shots, 0, "nothing flies");
    assert!(ground.is_empty(), "it never fires on the ground");
    assert_eq!(candidates(&w, Side::Defender, "aa_team"), []);

    let drone = aircraft(&mut w, "recon_drone", vec2(300.0, 80.0));
    // One soldier: his first missile after 3 s of aiming, then one every 12 s (± jitter).
    let (ground, air, shots) = fire_for(&mut w, 20 * 40);
    assert!(ground.is_empty(), "{} hits on the ground", ground.len());
    assert!((3..=4).contains(&shots), "{shots} shots in 40 s");
    assert!(
        air.iter()
            .all(|h| h.aircraft == drone && h.side == Side::Defender)
    );
    assert!(air.iter().any(|h| h.damage > 0.0), "a hit in {shots} shots");
}

#[test]
fn only_a_tracked_aircraft_is_fired_at() {
    let mut w = world("aa_team");
    // 1,000 m from the nearest defender: past `air.sight` (700 m), but within the missile's
    // slant range (1,500 m).
    aircraft(&mut w, "recon_drone", vec2(1020.0, 80.0));
    assert_eq!(w.vision.tracked(Side::Defender), &[] as &[AircraftId]);
    let (_, air, shots) = fire_for(&mut w, 20 * 20);
    assert_eq!((air.len(), shots), (0, 0));
}

#[test]
fn an_aircraft_above_the_ceiling_or_out_of_range_is_out_of_reach() {
    // An MG reaches 300 m up: the drone at 500 m is out of its reach, a helicopter at
    // 100 m isn't.
    let mut w = world("mg_team");
    aircraft(&mut w, "recon_drone", vec2(40.0, 80.0));
    let (ground, _, shots) = fire_for(&mut w, 20 * 10);
    assert_eq!(shots, 0, "the drone flies too high");
    assert!(!ground.is_empty(), "so it fires on the riflemen");

    let mut w = world("mg_team");
    let heli = aircraft(&mut w, "test_helicopter", vec2(40.0, 80.0));
    let (_, air, shots) = fire_for(&mut w, 20 * 10);
    assert!(shots > 0 && air.iter().all(|h| h.aircraft == heli));

    // 500 m off on the ground: past the MG's 400 m slant range.
    let mut w = world("mg_team");
    aircraft(&mut w, "test_helicopter", vec2(520.0, 80.0));
    let (_, _, shots) = fire_for(&mut w, 20 * 10);
    assert_eq!(shots, 0);
}

#[test]
fn a_gun_that_reaches_both_takes_the_aircraft_first() {
    let mut w = world("aa_gun");
    // The riflemen first: it fires on the ground with nothing in the air.
    let (ground, _, shots) = fire_for(&mut w, 20 * 5);
    assert!(!ground.is_empty(), "no shot on the ground");
    assert_eq!(shots, 0);
    aircraft(&mut w, "recon_drone", vec2(200.0, 160.0));
    // It aims at the drone (a new target's aim time) and fires only at it from then on.
    let (ground, air, shots) = fire_for(&mut w, 20 * 10);
    assert!(shots > 10, "{shots}");
    assert_eq!(air.len(), shots);
    let late = fire_for(&mut w, 20 * 5).0;
    assert!(
        late.is_empty(),
        "no ground fire while the drone is in reach"
    );
    let _ = ground;
}

#[test]
fn a_shot_at_an_aircraft_shows_the_shooter_and_turns_his_aim() {
    let mut w = world("aa_gun");
    let drone = aircraft(&mut w, "recon_drone", vec2(200.0, 160.0));
    let gun = w
        .forces
        .agents
        .iter()
        .find(|(_, a)| a.pos == vec2(20.0, 80.0))
        .map(|(id, _)| id)
        .unwrap();
    let mut flashes = 0;
    for _ in 0..20 * 5 {
        fire(
            &mut w.combat,
            &w.forces,
            &w.rosters,
            &w.map,
            &w.vision,
            &w.air,
            &w.content,
            w.clock,
            &mut w.rng,
            &mut w.events.hits,
            &mut w.events.air_hits,
            &mut w.events.fired,
            &mut w.events.explosions,
            &mut w.events.out,
        );
        flashes += w.events.fired.drain().count();
        w.events.hits.clear();
        w.events.air_hits.clear();
        w.events.out.clear();
        w.events.explosions.clear();
        w.clock = Tick(w.clock.0 + 1);
    }
    assert!(flashes > 0, "its shots show where it is");
    assert!(matches!(
        w.combat.aim(gun),
        Some(Aim::Tracking { aircraft, .. }) if aircraft == drone
    ));
}

#[test]
fn a_falling_aircraft_draws_no_more_fire() {
    let mut w = world("aa_gun");
    let drone = aircraft(&mut w, "recon_drone", vec2(200.0, 160.0));
    w.air.get_mut_for_test(drone).unwrap().flight =
        Flight::downed(Tick(0), vec2(200.0, 160.0), 0.0, 40.0);
    let (ground, _, shots) = fire_for(&mut w, 20 * 5);
    assert_eq!(shots, 0);
    assert!(!ground.is_empty(), "back to the ground");
}
