//! M22's aircraft, one rule each, on hand-built stores (as `tests.rs`): the gunship's fire,
//! a lift's flight, and the jump. (Whole battles: `tests/abilities/lifts.rs`.)

use super::tests::{SECOND, Tick1, hit, only, tick};
use crate::abilities::{Aimed, Origin, Reload};
use crate::air::Cargo;
use crate::air::stops::STANDOFF;
use crate::core::events::{Cast, Cause};
use crate::core::ids::SquadId;
use crate::core::math::{Vec2, vec2};
use crate::forces::{Side, SquadOrder};
use crate::output::PresentationEvent;
use crate::testing::{TestMap, TestWorld, at};
use crate::world::World;

const PAD: Vec2 = vec2(20.0, 100.0);
const CENTER: Vec2 = vec2(240.0, 100.0);

/// A 400 × 200 m open map with the shipped units, the defender's spotter beside `CENTER`, and
/// the attacker's `unit` with a soldier at each of `at`.
fn world(unit: &str, at: &[Vec2]) -> World {
    TestWorld::shipped()
        .map(TestMap::open(200, 100))
        .squad(
            "forward_observer",
            Side::Defender,
            SquadOrder::Hold,
            &[CENTER + vec2(0.0, 40.0)],
        )
        .squad(unit, Side::Attacker, SquadOrder::Hold, at)
        .build()
}

fn cast(w: &World, ability: &str, target: Aimed, from: Vec2) -> Cast {
    Cast {
        side: Side::Defender,
        ability: w.content.ability_id(ability).unwrap(),
        target,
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

/// The ticks of the gunship's shots.
fn shots(ticks: &[(u32, Tick1)]) -> Vec<u32> {
    ticks
        .iter()
        .filter(|(_, d)| {
            d.events
                .iter()
                .any(|e| matches!(e, PresentationEvent::Shot { .. }))
        })
        .map(|(t, _)| *t)
        .collect()
}

/// When the gunship is on station: its flight from the pad to its area's middle, rounded up.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn on_station(w: &World) -> u32 {
    let kind = w.content.aircraft_kinds().find(|(_, k)| k.id == "gunship");
    ((CENTER - PAD).length() / kind.unwrap().1.speed * 20.0).ceil() as u32
}

#[test]
fn the_gunship_hovers_at_its_areas_edge_and_fires_at_what_its_side_sees() {
    let enemy = CENTER + vec2(30.0, 0.0);
    let mut w = world("rifle_squad", &[enemy]);
    let c = cast(&w, "gunship", Aimed::Point { at: CENTER }, PAD);
    let there = on_station(&w);
    let ticks = run(&mut w, 0, there + 2 * SECOND, &[c]);
    let (_, pos) = only(&w.air);
    assert!(((pos - CENTER).length() - 120.0 * STANDOFF).abs() < 0.5);
    // From its first tick on station, then every second.
    let fired = shots(&ticks);
    assert_eq!(fired, [there, there + 20]);
    let cannon = w.content.weapons().find(|(_, x)| x.id == "gunship_cannon");
    let cannon = cannon.unwrap().0.0;
    for (_, d) in ticks.iter().filter(|(_, d)| !d.hits.is_empty()) {
        assert_eq!(d.hits[0].source, Cause::Weapon { weapon: cannon });
        assert_eq!(d.blasts.len(), 1, "its shell bursts");
    }
    // 30 s on station, then home.
    let rest = run(&mut w, there + 2 * SECOND, there + 45 * SECOND, &[]);
    assert_eq!(shots(&rest).last(), Some(&(there + 29 * SECOND)));
    assert!(w.air.is_empty(), "home");
}

#[test]
fn it_holds_fire_at_what_is_unseen_outside_or_gone() {
    // Outside its zone, though in its reach and seen.
    let mut w = world("rifle_squad", &[CENTER + vec2(125.0, 0.0)]);
    let c = cast(&w, "gunship", Aimed::Point { at: CENTER }, PAD);
    let end = on_station(&w) + 5 * SECOND;
    assert_eq!(shots(&run(&mut w, 0, end, &[c])).len(), 0);
    // In its zone, but nobody of its side sees it.
    let mut w = TestWorld::shipped()
        .map(TestMap::open(200, 100))
        .squad("rifle_squad", Side::Attacker, SquadOrder::Hold, &[CENTER])
        .build();
    let c = cast(&w, "gunship", Aimed::Point { at: CENTER }, PAD);
    assert_eq!(shots(&run(&mut w, 0, end, &[c])).len(), 0);
}

#[test]
fn it_takes_the_vehicle_before_the_nearer_soldier_and_stops_when_shot_down() {
    let truck = CENTER + vec2(60.0, 0.0);
    let mut w = TestWorld::shipped()
        .map(TestMap::open(200, 100))
        .squad(
            "forward_observer",
            Side::Defender,
            SquadOrder::Hold,
            &[CENTER + vec2(0.0, 40.0)],
        )
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &[CENTER - vec2(30.0, 0.0)],
        )
        .squad("apc", Side::Attacker, SquadOrder::Hold, &[truck])
        .build();
    let c = cast(&w, "gunship", Aimed::Point { at: CENTER }, PAD);
    let there = on_station(&w);
    let ticks = run(&mut w, 0, there + SECOND, &[c]);
    let apc = w
        .forces
        .agents
        .iter()
        .find(|(_, a)| (a.pos - truck).length() < 1.0)
        .unwrap()
        .0;
    let hits: Vec<_> = ticks.iter().flat_map(|(_, d)| &d.hits).collect();
    assert!(!hits.is_empty() && hits.iter().all(|h| h.target == apc));
    let (id, _) = only(&w.air);
    tick(&mut w, there + SECOND, &[], &[hit(id, 5000.0)]);
    let after = run(&mut w, there + SECOND + 1, there + 10 * SECOND, &[]);
    assert_eq!(shots(&after).len(), 0);
}

/// The defender's rifle squad of four (hurt and rattled) at (100, 100), to be lifted to
/// (300, 60), and the squad.
fn lift_world() -> (World, SquadId, Aimed) {
    let four = [
        at(98.0, 100.0),
        at(102.0, 100.0),
        at(100.0, 98.0),
        at(100.0, 102.0),
    ];
    let mut w = TestWorld::shipped()
        .map(TestMap::open(200, 100))
        .squad("rifle_squad", Side::Defender, SquadOrder::Hold, &four)
        .build();
    let (squad, _) = w.forces.squads.iter().next().unwrap();
    for (i, (_, a)) in w.forces.agents.iter_mut().enumerate() {
        a.health = 90.0 - 10.0 * [0.0, 1.0, 2.0, 3.0][i];
        a.suppression = 0.2;
    }
    let aimed = Aimed::Lift {
        squad,
        from: vec2(100.0, 100.0),
        to: vec2(300.0, 60.0),
    };
    (w, squad, aimed)
}

#[test]
fn a_lift_takes_its_squad_aboard_and_sets_it_down_as_it_was() {
    let (mut w, squad, aimed) = lift_world();
    let c = cast(&w, "airlift", aimed, PAD);
    // 80 m at 60 m/s (27 ticks), 4 s on the ground, 203.96 m (68 ticks), 3 s on the ground.
    let boards = 27 + 80;
    let out = boards + 68 + 60;
    run(&mut w, 0, 27, &[c]);
    for t in 27..boards {
        tick(&mut w, t, &[], &[]);
        assert_eq!(only(&w.air).1, vec2(100.0, 100.0), "{t}: on the ground");
    }
    assert_eq!(w.forces.agents.len(), 4);
    tick(&mut w, boards, &[], &[]);
    assert_eq!(w.forces.agents.len(), 0, "aboard");
    assert!(
        w.forces.squads.get(squad).is_some(),
        "the squad is still one"
    );
    let (id, _) = only(&w.air);
    assert!(
        matches!(&w.air.get(id).unwrap().cargo, Cargo::Squad { riders, .. } if riders.len() == 4)
    );
    run(&mut w, boards + 1, out, &[]);
    assert_eq!(w.forces.agents.len(), 0);
    let done = tick(&mut w, out, &[], &[]);
    let mut health: Vec<f32> = Vec::new();
    for (_, a) in w.forces.agents.iter() {
        assert_eq!(a.squad, squad);
        assert!((a.pos - vec2(300.0, 60.0)).length() < 6.0, "{:?}", a.pos);
        assert!((a.suppression - 0.2).abs() < 1e-6);
        health.push(a.health);
    }
    health.sort_by(f32::total_cmp);
    assert_eq!(health, [60.0, 70.0, 80.0, 90.0]);
    assert!(
        done.events
            .iter()
            .any(|e| matches!(e, PresentationEvent::SquadLanded { .. }))
    );
    assert_eq!(w.air.get(id).unwrap().cargo, Cargo::Empty);
    assert_eq!(w.abilities.strikes().count(), 0);
    run(&mut w, out + 1, out + 20 * SECOND, &[]);
    assert!(w.air.is_empty(), "home");
}

#[test]
fn a_squad_that_left_is_not_picked_up_and_the_helicopter_goes_home() {
    let (mut w, squad, aimed) = lift_world();
    let c = cast(&w, "airlift", aimed, PAD);
    for (_, a) in w.forces.agents.iter_mut() {
        a.pos += vec2(40.0, 0.0);
    }
    let ticks = run(&mut w, 0, 27 + 80 + 1, &[c]);
    let missed = ticks
        .iter()
        .flat_map(|(_, d)| &d.events)
        .filter(|e| matches!(e, PresentationEvent::LiftMissed { .. }))
        .count();
    assert_eq!(missed, 1);
    assert_eq!(w.abilities.strikes().count(), 0, "the strike is over");
    assert_eq!(w.forces.agents.of_squad(squad).count(), 4);
    run(&mut w, 108, 108 + 4 * SECOND, &[]);
    assert!(w.air.is_empty(), "straight home: 80 m");
}

#[test]
fn shot_down_loaded_everyone_aboard_is_lost_where_it_crashes() {
    let (mut w, squad, aimed) = lift_world();
    let c = cast(&w, "airlift", aimed, PAD);
    run(&mut w, 0, 130, &[c]);
    let (id, _) = only(&w.air);
    tick(&mut w, 130, &[], &[hit(id, 5000.0)]);
    let ticks = run(&mut w, 131, 131 + 10 * SECOND, &[]);
    let events: Vec<_> = ticks.iter().flat_map(|(_, d)| &d.events).collect();
    let crash = events.iter().find_map(|e| match e {
        PresentationEvent::AircraftCrashed { at, .. } => Some(*at),
        _ => None,
    });
    let crash = crash.expect("it crashed");
    let dead = events.iter().filter(|e| {
        matches!(e, PresentationEvent::Killed { at, side: Side::Defender, .. }
            if (*at - crash).length() < 5.0)
    });
    assert_eq!(dead.count(), 4);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, PresentationEvent::SquadDestroyed { .. }))
    );
    assert!(w.forces.squads.get(squad).is_none());
    assert_eq!(w.abilities.strikes().count(), 0);
}

#[test]
fn shot_down_empty_it_loses_nobody() {
    let (mut w, squad, aimed) = lift_world();
    let c = cast(&w, "airlift", aimed, PAD);
    run(&mut w, 0, 107, &[c]);
    let (id, _) = only(&w.air);
    // In the very tick they board: shot down first, so they stay.
    tick(&mut w, 107, &[], &[hit(id, 5000.0)]);
    let ticks = run(&mut w, 108, 108 + 15 * SECOND, &[]);
    assert_eq!(w.forces.agents.of_squad(squad).count(), 4);
    let lost = ticks
        .iter()
        .flat_map(|(_, d)| &d.events)
        .any(|e| matches!(e, PresentationEvent::Killed { .. }));
    assert!(!lost);
    assert!(w.abilities.strikes().next().is_none(), "its strike is over");
}

/// When the paratroopers jump: 240 m at 100 m/s, then 1 s.
const JUMP: u32 = 48 + SECOND;

#[test]
fn paratroopers_land_as_a_squad_scattered_over_their_area() {
    let mut w = TestWorld::shipped().map(TestMap::open(200, 100)).build();
    let entry = vec2(0.0, 100.0);
    let c = cast(&w, "paratroopers", Aimed::Point { at: CENTER }, entry);
    let ticks = run(&mut w, 0, JUMP + 1, &[c]);
    let PresentationEvent::Jumped { from, points, .. } = ticks[JUMP as usize]
        .1
        .events
        .iter()
        .find(|e| matches!(e, PresentationEvent::Jumped { .. }))
        .expect("they jumped")
        .clone()
    else {
        unreachable!()
    };
    assert!((from - CENTER).length() < 6.0, "over the middle: {from:?}");
    assert!(w.forces.squads.is_empty(), "nobody on the ground yet");
    // The plane shot down right after: they come down all the same.
    let (id, _) = only(&w.air);
    tick(&mut w, JUMP + 1, &[], &[hit(id, 5000.0)]);
    run(&mut w, JUMP + 2, JUMP + 7 * SECOND, &[]);
    assert!(w.forces.squads.is_empty());
    tick(&mut w, JUMP + 7 * SECOND, &[], &[]);
    let (_, squad) = w.forces.squads.iter().next().expect("a squad");
    assert_eq!(squad.side, Side::Defender);
    assert_eq!(w.content.unit(squad.unit).id, "assault_squad");
    let landed: Vec<Vec2> = w.forces.agents.iter().map(|(_, a)| a.pos).collect();
    assert_eq!(landed, points);
    assert_eq!(landed.len(), 10);
    assert!(landed.iter().all(|p| (*p - CENTER).length() <= 35.0));
    assert_eq!(w.forces.sticks.len(), 0);
}

#[test]
fn a_plane_shot_down_first_drops_nobody() {
    let mut w = TestWorld::shipped().map(TestMap::open(200, 100)).build();
    let entry = vec2(0.0, 100.0);
    let c = cast(&w, "paratroopers", Aimed::Point { at: CENTER }, entry);
    run(&mut w, 0, 30, &[c]);
    let (id, _) = only(&w.air);
    tick(&mut w, 30, &[], &[hit(id, 5000.0)]);
    run(&mut w, 31, 20 * SECOND, &[]);
    assert!(w.forces.squads.is_empty() && w.forces.sticks.is_empty());
}

#[test]
fn nobody_lands_in_the_water() {
    // A river 40 m wide across the area's middle.
    let row = format!("{}{}{}", ".".repeat(110), "~".repeat(20), ".".repeat(70));
    let rows: Vec<&str> = vec![row.as_str(); 100];
    let mut w = TestWorld::shipped().map(TestMap::rows(&rows)).build();
    let c = cast(
        &w,
        "paratroopers",
        Aimed::Point { at: CENTER },
        vec2(0.0, 100.0),
    );
    run(&mut w, 0, JUMP + 7 * SECOND + 1, &[c]);
    assert_eq!(w.forces.agents.len(), 10);
    for (_, a) in w.forces.agents.iter() {
        assert!(!(220.0..260.0).contains(&a.pos.x), "{:?}", a.pos);
    }
}
