//! The air search radar (plan M19): what a side tracks with and without one, the warning on
//! the radio, and the SAM battery's cued range, which goes with its radar.

use slotmap::SlotMap;

use super::*;
use crate::air::{Aircraft, Flight};
use crate::core::clock::Tick;
use crate::core::events::{BlastArea, EventQueue, Explosion};
use crate::core::ids::{AircraftId, StrikeId};

/// A field 2 km long: the defender's SAM battery at (20, 40) m and, with `radar`, its air
/// search radar beside it (cells 15–17 × 25–27, its middle at (33, 53) m). With `spotter`,
/// a defender rifle squad far out at x 1,750 m, which sees the aircraft there by itself.
fn world(radar: bool, spotter: bool) -> World {
    let mut b = TestWorld::shipped().map(TestMap::open(1000, 40)).squad(
        "sam_battery",
        Side::Defender,
        SquadOrder::Hold,
        &[vec2(20.0, 40.0)],
    );
    if radar {
        b = b.structure("air_search_radar", Side::Defender, 15, 25);
    }
    if spotter {
        b = b.squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &line(1750.0, 4),
        );
    }
    b.build()
}

/// An aircraft of `kind` and `side` hanging at `at` as `strike`'s carrier `carrier`
/// (nothing moves it here).
fn aircraft(
    w: &mut World,
    side: Side,
    kind: &str,
    at: Vec2,
    strike: StrikeId,
    carrier: u8,
) -> AircraftId {
    let (def, k) = w
        .content
        .aircraft_kinds()
        .find(|(_, k)| k.id == kind)
        .unwrap();
    let health = k.health;
    w.air.insert_for_test(Aircraft {
        side,
        def,
        strike,
        carrier,
        health,
        pos: at,
        heading: std::f32::consts::PI,
        flight: Flight::Orbit {
            home: at,
            center: at,
            radius: 1.0,
            launched: Tick(0),
            arrive: Tick(0),
            leave: Tick(u32::MAX),
            speed: 1.0,
        },
        duty: crate::air::Duty::Carry,
        cargo: crate::air::Cargo::Empty,
    })
}

/// What each side tracks now, and the warnings that came of it.
fn track(w: &mut World) -> Vec<PresentationEvent> {
    crate::vision::track(
        &mut w.vision,
        &w.air,
        &w.map,
        &w.forces.squads,
        &w.rosters,
        &w.content,
        &mut w.events.out,
    );
    w.events.out.drain().collect()
}

/// `ticks` ticks of `fire` alone: how many shots the defender fired at aircraft.
fn air_shots(w: &mut World, ticks: u32) -> usize {
    let mut shots = 0;
    for _ in 0..ticks {
        let (_, events) = fire_once(w);
        w.events.air_hits.drain().for_each(drop);
        shots += events
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    PresentationEvent::AirShot {
                        side: Side::Defender,
                        ..
                    }
                )
            })
            .count();
        w.clock = Tick(w.clock.0 + 1);
    }
    shots
}

/// Blows the defender's radar away.
fn destroy_radar(w: &mut World) {
    w.events.explosions.push(Explosion {
        area: BlastArea::Circle {
            at: vec2(33.0, 53.0),
            radius: 4.0,
        },
        damage: 0.0,
        suppression: 0.0,
        structure_damage: 5000.0,
        from: Blast::Demolition,
    });
    crate::map::demolish(
        &mut w.map,
        &w.content,
        &EventQueue::default(),
        &mut w.events.map_changed,
        &mut w.events.explosions,
        &mut w.events.collapses,
        &mut w.events.out,
    );
    w.events.out.clear();
    assert_eq!(w.map.structures().len(), 0, "the radar is gone");
}

fn strikes(n: usize) -> Vec<StrikeId> {
    let mut map = SlotMap::<StrikeId, ()>::with_key();
    (0..n).map(|_| map.insert(())).collect()
}

#[test]
fn without_a_radar_a_side_tracks_only_aircraft_near_its_squads() {
    let s = strikes(2);
    let mut w = world(false, false);
    let far = aircraft(
        &mut w,
        Side::Attacker,
        "bomber_jet",
        vec2(1800.0, 40.0),
        s[0],
        0,
    );
    let near = aircraft(
        &mut w,
        Side::Attacker,
        "recon_drone",
        vec2(500.0, 40.0),
        s[1],
        0,
    );
    track(&mut w);
    assert_eq!(w.vision.tracked(Side::Defender), [near]);

    let mut w = world(true, false);
    let far_seen = aircraft(
        &mut w,
        Side::Attacker,
        "bomber_jet",
        vec2(1800.0, 40.0),
        s[0],
        0,
    );
    let near_seen = aircraft(
        &mut w,
        Side::Attacker,
        "recon_drone",
        vec2(500.0, 40.0),
        s[1],
        0,
    );
    track(&mut w);
    assert_eq!(w.vision.tracked(Side::Defender), [far_seen, near_seen]);
    assert_eq!(far, far_seen, "the same slots in both worlds");
}

#[test]
fn an_enemy_radar_tracks_nothing_for_us() {
    let s = strikes(1);
    let mut w = TestWorld::shipped()
        .map(TestMap::open(1000, 40))
        .structure("air_search_radar", Side::Attacker, 15, 25)
        .build();
    let ours = aircraft(
        &mut w,
        Side::Defender,
        "bomber_jet",
        vec2(1800.0, 40.0),
        s[0],
        0,
    );
    aircraft(
        &mut w,
        Side::Attacker,
        "bomber_jet",
        vec2(100.0, 40.0),
        s[0],
        1,
    );
    track(&mut w);
    assert_eq!(w.vision.tracked(Side::Attacker), [ours]);
    assert_eq!(w.vision.tracked(Side::Defender), [], "no squads, no radar");
}

#[test]
fn a_side_is_warned_once_per_strike() {
    let s = strikes(2);
    let mut w = world(true, false);
    let bomber = w
        .content
        .aircraft_kinds()
        .find(|(_, k)| k.id == "bomber_jet")
        .unwrap()
        .0;
    aircraft(
        &mut w,
        Side::Attacker,
        "bomber_jet",
        vec2(1800.0, 40.0),
        s[0],
        0,
    );
    aircraft(
        &mut w,
        Side::Attacker,
        "bomber_jet",
        vec2(1820.0, 60.0),
        s[0],
        1,
    );
    let heard = track(&mut w);
    assert_eq!(
        heard,
        [PresentationEvent::AircraftSpotted {
            at: vec2(1800.0, 40.0),
            heading: std::f32::consts::PI,
            aircraft: bomber.0,
            side: Side::Attacker,
            by: Side::Defender,
        }],
        "one line for the pair"
    );
    assert_eq!(track(&mut w), [], "not again while it flies");
    aircraft(
        &mut w,
        Side::Attacker,
        "recon_drone",
        vec2(900.0, 40.0),
        s[1],
        0,
    );
    assert_eq!(track(&mut w).len(), 1, "a new strike is a new line");
    assert_eq!(w.vision.warned(Side::Defender), [s[0], s[1]]);
}

#[test]
fn a_side_is_not_warned_of_what_it_does_not_track() {
    let s = strikes(1);
    let mut w = world(false, false);
    aircraft(
        &mut w,
        Side::Attacker,
        "bomber_jet",
        vec2(1800.0, 40.0),
        s[0],
        0,
    );
    assert_eq!(track(&mut w), []);
    assert_eq!(w.vision.warned(Side::Defender), []);
}

#[test]
fn the_sam_battery_reaches_far_only_while_its_radar_stands() {
    let s = strikes(1);
    let mut w = world(true, true);
    // 1,780 m out on the ground, 600 m up: some 1,880 m slant, past its own 1,000 m.
    let bomber = aircraft(
        &mut w,
        Side::Attacker,
        "bomber_jet",
        vec2(1800.0, 40.0),
        s[0],
        0,
    );
    track(&mut w);
    // Its first missile after 3 s of aiming, then one every 10 s.
    let shots = air_shots(&mut w, 20 * 15);
    assert!(shots >= 1, "{shots} shots under the radar");

    destroy_radar(&mut w);
    track(&mut w);
    assert_eq!(
        w.vision.tracked(Side::Defender),
        [bomber],
        "the spotter still sees it"
    );
    assert_eq!(air_shots(&mut w, 20 * 30), 0, "out of its reach alone");
}

#[test]
fn without_a_radar_the_sam_battery_still_reaches_close() {
    let s = strikes(1);
    let mut w = world(false, false);
    // 680 m out on the ground, 600 m up: some 910 m slant, within its own 1,000 m.
    aircraft(
        &mut w,
        Side::Attacker,
        "bomber_jet",
        vec2(700.0, 40.0),
        s[0],
        0,
    );
    track(&mut w);
    assert!(air_shots(&mut w, 20 * 15) >= 1);
}
