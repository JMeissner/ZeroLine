//! M21's carriers on station, one rule each, on hand-built stores (as `tests.rs`): the
//! AWACS's circle and reveal, a loitering munition's dive, and fighters' fire.

use super::tests::{SECOND, Tick1, bombs, hit, only, tick};
use crate::abilities::{Dive, EffectKind, Origin, Reload};
use crate::air::flight::ORBIT_SHARE;
use crate::air::{Aircraft, Duty, Flight, patrol};
use crate::core::clock::Tick;
use crate::core::events::{Blast, Cast, EventQueue};
use crate::core::ids::StrikeId;
use crate::core::math::{Vec2, vec2};
use crate::forces::{Side, SquadOrder};
use crate::orders::Target;
use crate::output::PresentationEvent;
use crate::testing::{TestMap, TestWorld};
use crate::world::World;

const CENTER: Vec2 = vec2(200.0, 100.0);

/// A 400 × 200 m open map, an attacker `unit` (`jeep` or `soldier`) holding at each of
/// `at`.
fn world_with(unit: &str, at: &[Vec2]) -> World {
    let mut t = TestWorld::new().map(TestMap::open(200, 100));
    for &p in at {
        t = t.squad(unit, Side::Attacker, SquadOrder::Hold, &[p]);
    }
    t.build()
}

/// The defender's `ability` over `CENTER`, flown from `from`.
fn cast(w: &World, ability: &str, from: Vec2) -> Cast {
    Cast {
        side: Side::Defender,
        ability: w.content.ability_id(ability).unwrap(),
        target: Target::Point { at: CENTER },
        reload: Reload::Side,
        origin: Origin::From { at: from },
    }
}

/// Runs ticks `from..to`, the first with `casts`; every tick's result.
fn run(w: &mut World, from: u32, to: u32, casts: &[Cast]) -> Vec<(u32, Tick1)> {
    (from..to)
        .map(|t| {
            let now = if t == from { casts } else { &[] };
            (t, tick(w, t, now, &[]))
        })
        .collect()
}

#[test]
fn the_awacs_circles_wide_and_its_reveal_ends_when_it_is_shot_down() {
    let mut w = world_with("soldier", &[]);
    let c = cast(&w, "awacs", vec2(0.0, 100.0));
    run(&mut w, 0, 6 * SECOND, &[c]);
    let (id, at) = only(&w.air);
    let orbit = 350.0 * ORBIT_SHARE;
    assert!(((at - CENTER).length() - orbit).abs() < 0.5, "{at:?}");
    let effects: Vec<_> = w.effects.iter().map(|(_, e)| e.kind).collect();
    assert_eq!(
        effects,
        [EffectKind::Reveal {
            at: CENTER,
            radius: 350.0
        }]
    );
    let t = 6 * SECOND;
    tick(&mut w, t, &[], &[hit(id, 400.0)]);
    tick(&mut w, t + 1, &[], &[]);
    assert!(w.effects.is_empty(), "the reveal ended with its carrier");
}

#[test]
fn a_munition_dives_on_a_vehicle_in_its_zone_and_is_spent_there() {
    let jeep = vec2(240.0, 100.0);
    let mut w = world_with("jeep", &[jeep]);
    let c = cast(&w, "loitering_munition", vec2(20.0, 20.0));
    let ticks = run(&mut w, 0, 10 * SECOND, &[c]);
    let blasts: Vec<_> = ticks
        .iter()
        .flat_map(|(t, d)| d.blasts.iter().map(move |b| (*t, b.area.circle().0)))
        .collect();
    let [(landed, at)] = blasts[..] else {
        panic!("one impact: {blasts:?}")
    };
    // On the jeep, once its circle is reached (3 s) and the dive flown.
    assert!((at - jeep).length() < 1e-3, "{at:?}");
    assert!(landed > 3 * SECOND && landed < 5 * SECOND, "{landed}");
    assert!(w.air.is_empty(), "spent");
    let crashed = ticks
        .iter()
        .flat_map(|(_, d)| &d.events)
        .any(|e| matches!(e, PresentationEvent::AircraftCrashed { .. }));
    assert!(!crashed, "a spent munition doesn't crash");
}

#[test]
fn a_munition_shot_down_in_its_dive_lands_nothing() {
    let mut w = world_with("jeep", &[vec2(240.0, 100.0)]);
    let c = cast(&w, "loitering_munition", vec2(20.0, 20.0));
    let mut t = 0;
    tick(&mut w, t, &[c], &[]);
    // Until it dives.
    while !w
        .abilities
        .strikes()
        .any(|(_, s)| matches!(s.dive, Dive::On { .. }))
    {
        t += 1;
        tick(&mut w, t, &[], &[]);
        assert!(t < 6 * SECOND, "it never dove");
    }
    let (id, _) = only(&w.air);
    assert!(matches!(w.air.get(id).unwrap().flight, Flight::Dive { .. }));
    let mut blasts = tick(&mut w, t + 1, &[], &[hit(id, 30.0)]).blasts;
    for t in t + 2..10 * SECOND {
        blasts.extend(tick(&mut w, t, &[], &[]).blasts);
    }
    assert_eq!(bombs(&blasts), 0, "{blasts:?}");
}

#[test]
fn a_munition_with_no_vehicle_flies_home_without_an_impact() {
    // A soldier of the enemy's in the zone: a munition dives on vehicles only.
    let mut w = world_with("soldier", &[CENTER]);
    let c = cast(&w, "loitering_munition", vec2(20.0, 20.0));
    let ticks = run(&mut w, 0, 45 * SECOND, &[c]);
    let blasts: Vec<_> = ticks.iter().flat_map(|(_, d)| d.blasts.clone()).collect();
    assert_eq!(bombs(&blasts), 0);
    assert_eq!(w.abilities.strikes().count(), 0, "its strike is over");
    assert!(w.air.is_empty(), "it flew home");
}

/// An aircraft kind's id and health.
fn kind(w: &World, id: &str) -> (crate::core::ids::AircraftDefId, f32) {
    let (def, k) = w
        .content
        .aircraft_kinds()
        .find(|(_, k)| k.id == id)
        .unwrap();
    (def, k.health)
}

/// A defender fighter patrolling 100 m round (100, 100), and an attacker `enemy_kind` at
/// `at`.
fn patrol_world(enemy_kind: &str, at: Vec2) -> World {
    let mut w = world_with("soldier", &[]);
    let orbit = |at: Vec2| Flight::Orbit {
        home: at,
        center: at,
        radius: 1.0,
        launched: Tick(0),
        arrive: Tick(0),
        leave: Tick(u32::MAX),
        speed: 1.0,
    };
    let (fighter, health) = kind(&w, "fighter");
    w.air.insert_for_test(Aircraft {
        side: Side::Defender,
        def: fighter,
        strike: StrikeId::default(),
        carrier: 0,
        health,
        pos: vec2(100.0, 100.0),
        heading: 0.0,
        flight: orbit(vec2(100.0, 100.0)),
        duty: Duty::Patrol {
            center: vec2(100.0, 100.0),
            radius: 100.0,
            from: Tick(0),
            until: Tick(1000),
            next_shot: Tick(0),
        },
    });
    let (enemy, health) = kind(&w, enemy_kind);
    w.air.insert_for_test(Aircraft {
        side: Side::Attacker,
        def: enemy,
        strike: StrikeId::default(),
        carrier: 0,
        health,
        pos: at,
        heading: 0.0,
        flight: orbit(at),
        duty: Duty::Carry,
    });
    w
}

/// One round of patrol fire at `t`: the hits and the shots.
fn fire(w: &mut World, t: u32) -> (usize, Vec<PresentationEvent>) {
    let (mut hits, mut out) = (EventQueue::default(), EventQueue::default());
    patrol::fire(
        &mut w.air,
        &w.content,
        Tick(t),
        &mut w.rng,
        &mut hits,
        &mut out,
    );
    (hits.drain().count(), out.drain().collect())
}

#[test]
fn a_fighter_fires_at_an_enemy_over_its_zone_once_each_interval() {
    let mut w = patrol_world("bomber_jet", vec2(150.0, 100.0));
    let (hits, events) = fire(&mut w, 10);
    assert_eq!(hits, 1);
    assert!(matches!(
        events[..],
        [PresentationEvent::AirShot {
            side: Side::Defender,
            ..
        }]
    ));
    // Not again until its weapon's interval (5 s) has passed.
    assert_eq!(fire(&mut w, 11).0, 0);
    assert_eq!(fire(&mut w, 10 + 5 * SECOND - 1).0, 0);
    assert_eq!(fire(&mut w, 10 + 5 * SECOND).0, 1);
}

#[test]
fn a_fighter_holds_fire_at_what_is_outside_its_zone_or_its_window() {
    // 300 m from the zone's middle: outside it, though in the missile's reach.
    let mut w = patrol_world("bomber_jet", vec2(400.0, 100.0));
    let rng = w.rng.clone();
    assert_eq!(fire(&mut w, 10).0, 0);
    assert_eq!(w.rng, rng, "nothing drawn without a target");
    // Over the zone but after its patrol.
    let mut w = patrol_world("bomber_jet", vec2(150.0, 100.0));
    assert_eq!(fire(&mut w, 1000).0, 0);
    // A falling one isn't fired at.
    let mut w = patrol_world("bomber_jet", vec2(150.0, 100.0));
    let ids: Vec<_> = w.air.iter().map(|(id, _)| id).collect();
    w.air.get_mut_for_test(ids[1]).unwrap().flight =
        Flight::downed(Tick(0), vec2(150.0, 100.0), 0.0, 100.0);
    assert_eq!(fire(&mut w, 10).0, 0);
}

#[test]
fn fighter_cover_shoots_down_an_enemy_air_strike_through_its_area() {
    let mut downed = 0;
    for seed in 1..=4 {
        let mut w = TestWorld::new()
            .seed(seed)
            .map(TestMap::open(200, 100))
            .build();
        let cover = cast(&w, "fighter_cover", vec2(0.0, 100.0));
        let strike = Cast {
            side: Side::Attacker,
            ability: w.content.ability_id("air_strike").unwrap(),
            target: Target::Line {
                from: vec2(260.0, 100.0),
                toward: vec2(160.0, 100.0),
            },
            reload: Reload::Side,
            origin: Origin::From {
                at: vec2(400.0, 60.0),
            },
        };
        tick(&mut w, 0, &[cover], &[]);
        let ticks = run(&mut w, SECOND, 15 * SECOND, &[strike]);
        let aam = w.content.weapons().find(|(_, x)| x.id == "aam").unwrap().0;
        for (_, d) in &ticks {
            for e in &d.events {
                if let PresentationEvent::AircraftDowned {
                    side: Side::Attacker,
                    weapon,
                    ..
                } = e
                {
                    assert_eq!(*weapon, aam.0);
                    downed += 1;
                }
            }
        }
        let bombs_fell: usize = ticks
            .iter()
            .map(|(_, d)| {
                d.blasts
                    .iter()
                    .filter(|b| matches!(b.from, Blast::Ability { .. }))
                    .count()
            })
            .sum();
        assert!(bombs_fell <= 16);
    }
    assert!(downed >= 2, "{downed} of 4 bombers shot down");
}
