//! Territory, one rule per test: small `TestWorld`s with soldiers placed by hand, and
//! `update` run on its own (nobody moves or fights).

use super::*;
use crate::behavior::SquadState;
use crate::core::events::{Demolish, EventQueue};
use crate::core::ids::DestructibleId;
use crate::core::math::{Vec2, vec2};
use crate::forces::SquadOrder;
use crate::testing::{TestMap, TestWorld, at, rect};
use crate::world::World;

const A: SectorId = SectorId(0);
const B: SectorId = SectorId(1);
const C: SectorId = SectorId(2);

/// Three sectors west to east, 20 m each: A | B | C, a river between B and C (columns 19
/// and 20) with one bridge (rows 4–5). Sector A's rally point is at (1, 9), B's at (29, 9),
/// C's at (49, 9).
fn strip() -> TestMap {
    let row = format!("{}~~{}", ".".repeat(19), ".".repeat(9));
    let sectors = format!("{}{}{}", "A".repeat(10), "B".repeat(10), "C".repeat(10));
    TestMap::rows(&[row.as_str(); 10])
        .sectors(&[sectors.as_str(); 10])
        .bridge("Bridge", rect(17, 4, 6, 2))
        .entry("East", at(59.0, 9.0))
}

/// `n` soldiers in a line from `from`, 1 m apart, eastward.
fn line(from: Vec2, n: u8) -> Vec<Vec2> {
    (0..n).map(|i| from + vec2(f32::from(i), 0.0)).collect()
}

/// The strip, held by the defender (A, B) and the attacker (C), with these squads.
fn world(squads: &[(Side, Vec<Vec2>)]) -> World {
    let mut t = TestWorld::new().map(strip()).attacker_holds(&['C']);
    for (side, agents) in squads {
        t = t.squad("soldier", *side, SquadOrder::Hold, agents);
    }
    t.build()
}

/// Runs `update` for `ticks` ticks from the world's clock; returns the events.
fn run(w: &mut World, ticks: u32) -> Vec<PresentationEvent> {
    run_with(w, ticks, &EventQueue::default())
}

fn run_with(w: &mut World, ticks: u32, changed: &EventQueue<MapChanged>) -> Vec<PresentationEvent> {
    let mut out = EventQueue::default();
    for _ in 0..ticks {
        update(
            &mut w.territory,
            &w.forces,
            &w.map,
            &w.content,
            w.clock,
            changed,
            &mut out,
        );
        w.clock = w.clock.next();
    }
    out.drain().collect()
}

/// Ticks until `sector` changes hands, at most `limit`.
fn ticks_to_take(w: &mut World, sector: SectorId, limit: u32) -> Option<u32> {
    let before = w.territory.holder(sector);
    (1..=limit).find(|_| {
        run(w, 1);
        w.territory.holder(sector) != before
    })
}

#[test]
fn four_soldiers_take_an_empty_sector_in_20_seconds() {
    let mut w = world(&[(Side::Attacker, line(at(5.0, 5.0), 4))]);
    let ticks = ticks_to_take(&mut w, A, 500).expect("taken");
    assert!((399..=401).contains(&ticks), "{ticks} ticks");
    assert_eq!(w.territory.holder(A), Side::Attacker);
    assert_eq!(w.territory.holder(B), Side::Defender);
}

#[test]
fn three_soldiers_dont() {
    let mut w = world(&[(Side::Attacker, line(at(5.0, 5.0), 3))]);
    assert_eq!(ticks_to_take(&mut w, A, 600), None);
    assert!(w.territory.control(A).capture.abs() < 1e-6);
}

#[test]
fn progress_decays_when_the_takers_leave() {
    let mut w = world(&[(Side::Attacker, line(at(5.0, 5.0), 4))]);
    run(&mut w, 200);
    let half = w.territory.control(A).capture;
    assert!((half - 0.5).abs() < 0.01, "{half}");
    // They walk out to their own sector.
    for (_, a) in w.forces.agents.iter_mut() {
        a.pos.x += 40.0;
    }
    run(&mut w, 20);
    let later = w.territory.control(A).capture;
    assert!((half - later - 0.05).abs() < 0.001, "{later}");
    run(&mut w, 400);
    assert!(w.territory.control(A).capture.abs() < 1e-6);
}

#[test]
fn a_holder_is_outnumbered_three_to_one() {
    let defenders = (Side::Defender, line(at(2.0, 15.0), 2));
    let mut contested = world(&[defenders.clone(), (Side::Attacker, line(at(5.0, 5.0), 5))]);
    run(&mut contested, 100);
    assert!(contested.territory.control(A).capture.abs() < 1e-6);
    assert!(contested.territory.contested(A));
    let mut taken = world(&[defenders, (Side::Attacker, line(at(5.0, 5.0), 6))]);
    assert!(ticks_to_take(&mut taken, A, 500).is_some());
}

#[test]
fn shaken_soldiers_dont_count_and_seated_ones_do() {
    let mut w = world(&[(Side::Attacker, line(at(5.0, 5.0), 4))]);
    let squad = w.forces.squads.iter().next().unwrap().0;
    for state in [
        SquadState::Routed {
            since: Tick(0),
            to: Rally::Home,
        },
        SquadState::FallingBack {
            since: Tick(0),
            to: Rally::Home,
        },
    ] {
        w.forces.squads.get_mut(squad).unwrap().state = state;
        run(&mut w, 10);
        assert_eq!(w.territory.presence(A), NOBODY);
    }
    // Presence counts positions, whatever the stance: soldiers seated in a building stand
    // in its sector.
    let mut w = TestWorld::new()
        .map(strip().building("House", rect(2, 1, 3, 3), 4))
        .attacker_holds(&['C'])
        .squad(
            "soldier",
            Side::Defender,
            SquadOrder::Hold,
            &line(at(5.0, 3.0), 4),
        )
        .build();
    run(&mut w, 1);
    assert_eq!(w.territory.presence(A).defender, 4);
}

#[test]
fn a_flip_sets_since_zeroes_the_progress_and_is_told_once() {
    let mut w = world(&[(Side::Attacker, line(at(5.0, 5.0), 4))]);
    let events = run(&mut w, 450);
    assert_eq!(
        events,
        [PresentationEvent::SectorTaken {
            sector: 0,
            by: Side::Attacker
        }]
    );
    let c = w.territory.control(A);
    assert_eq!(c.holder, Side::Attacker);
    assert!((399..=401).contains(&c.since.0), "{:?}", c.since);
    assert!(c.capture.abs() < 1e-6);
}

#[test]
fn momentum_rises_falls_decays_and_stays_in_bounds() {
    let mut w = world(&[(Side::Attacker, line(at(5.0, 5.0), 4))]);
    run(&mut w, 401);
    let gained = w.territory.momentum();
    assert!((gained - 0.25).abs() < 0.001, "{gained}");
    // 10 s at 0.002 per second.
    run(&mut w, 200);
    assert!((gained - w.territory.momentum() - 0.02).abs() < 0.001);

    // The defender takes a sector back: −0.25, but not below 0.
    let mut w = world(&[(Side::Defender, line(at(5.0, 5.0), 4))]);
    let lost = Control {
        holder: Side::Attacker,
        since: Tick(0),
        capture: 0.0,
    };
    w.territory.set(A, lost, 0.1);
    assert!(ticks_to_take(&mut w, A, 500).is_some());
    assert_eq!(w.territory.holder(A), Side::Defender);
    assert!(w.territory.momentum().abs() < 1e-6);

    // Not above 1.
    let mut w = world(&[(Side::Attacker, line(at(5.0, 5.0), 4))]);
    let nearly = Control {
        holder: Side::Defender,
        since: Tick(0),
        capture: 0.999,
    };
    w.territory.set(A, nearly, 0.95);
    run(&mut w, 1);
    assert_eq!(w.territory.holder(A), Side::Attacker);
    assert!((w.territory.momentum() - 1.0).abs() < 1e-6);
}

#[test]
fn a_border_over_water_is_crossable_at_a_bridge_until_its_blown() {
    let mut w = world(&[]);
    let borders = w.map.sectors.borders().to_vec();
    let bc = borders.iter().position(|b| (b.a, b.b) == (B, C)).unwrap();
    let ab = borders.iter().position(|b| (b.a, b.b) == (A, B)).unwrap();
    assert!(w.territory.crossable()[bc]);
    assert!(w.territory.crossable()[ab]);
    let changed = blow_the_bridge(&mut w);
    run_with(&mut w, 1, &changed);
    assert!(!w.territory.crossable()[bc]);
    assert!(w.territory.crossable()[ab]);
}

fn blow_the_bridge(w: &mut World) -> EventQueue<MapChanged> {
    let mut requests = EventQueue::default();
    requests.push(Demolish {
        target: DestructibleId(0),
    });
    let mut changed = EventQueue::default();
    crate::map::demolish(
        &mut w.map,
        &w.content,
        &requests,
        &mut changed,
        &mut EventQueue::default(),
        &mut EventQueue::default(),
        &mut EventQueue::default(),
    );
    changed
}

fn taken(w: &mut World, sector: SectorId, by: Side, since: Tick) {
    let momentum = w.territory.momentum();
    w.territory.set(
        sector,
        Control {
            holder: by,
            since,
            capture: 0.0,
        },
        momentum,
    );
}

#[test]
fn supply_runs_through_held_sectors_over_crossable_borders() {
    let mut w = world(&[]);
    assert_eq!(w.territory.supplied(&w.map), [true, true, true]);
    // The attacker takes B: connected to C over the bridge.
    taken(&mut w, B, Side::Attacker, Tick(0));
    assert_eq!(w.territory.supplied(&w.map), [true, true, true]);
    // The bridge is blown: B is cut off from C.
    let changed = blow_the_bridge(&mut w);
    run_with(&mut w, 1, &changed);
    assert_eq!(w.territory.supplied(&w.map), [true, false, true]);

    // An enemy sector between: the attacker holds A, the defender still B.
    let mut w = world(&[]);
    taken(&mut w, A, Side::Attacker, Tick(0));
    assert_eq!(w.territory.supplied(&w.map), [false, true, true]);
}

#[test]
fn the_rally_pick_is_the_nearest_safe_held_sector() {
    let mut w = world(&[]);
    let from = at(25.0, 9.0);
    assert_eq!(
        rally_pick(&w.territory, &w.map, Side::Defender, from),
        Rally::Sector(B)
    );
    // B contested: skipped, A instead.
    w.forces = world(&[(Side::Attacker, line(at(35.0, 15.0), 1))]).forces;
    w.territory.recount(&w.forces, &w.map);
    assert_eq!(
        rally_pick(&w.territory, &w.map, Side::Defender, from),
        Rally::Sector(A)
    );
    // The attacker holds C only, and C has a defender in it: home.
    w.forces = world(&[(Side::Defender, line(at(50.0, 15.0), 1))]).forces;
    w.territory.recount(&w.forces, &w.map);
    assert_eq!(
        rally_pick(&w.territory, &w.map, Side::Attacker, from),
        Rally::Home
    );
    // Same distance to A's and B's rally points: the lower ID.
    let w = world(&[]);
    let between = (w.map.rally_point(A) + w.map.rally_point(B)) * 0.5;
    assert_eq!(
        rally_pick(&w.territory, &w.map, Side::Defender, between),
        Rally::Sector(A)
    );
}

#[test]
fn a_forward_sector_is_taken_established_clear_and_supplied() {
    let mut w = world(&[]);
    let establish = w.content.territory().establish;
    let forward = |w: &World, clock: Tick| {
        let supplied = w.territory.supplied(&w.map);
        super::forward(&w.territory, &supplied, &w.content, clock)
    };
    // C is the attacker's starting sector: never forward.
    assert_eq!(forward(&w, Tick(10_000)), [false, false, false]);
    taken(&mut w, B, Side::Attacker, Tick(100));
    assert_eq!(forward(&w, Tick(100) + establish), [false, true, false]);
    assert_eq!(
        forward(&w, Tick(99) + establish),
        [false, false, false],
        "not before it's established"
    );
    // A defender in it.
    w.forces = world(&[(Side::Defender, line(at(25.0, 15.0), 1))]).forces;
    w.territory.recount(&w.forces, &w.map);
    assert_eq!(forward(&w, Tick(100) + establish), [false, false, false]);
    w.forces = world(&[]).forces;
    w.territory.recount(&w.forces, &w.map);
    // Cut off.
    let changed = blow_the_bridge(&mut w);
    run_with(&mut w, 1, &changed);
    taken(&mut w, B, Side::Attacker, Tick(100));
    assert_eq!(forward(&w, Tick(100) + establish), [false, false, false]);
}

#[test]
fn a_group_arrives_at_a_forward_sector_only_when_its_nearer_the_target() {
    let w = world(&[]);
    let entry = w.map.entries[0].at;
    let none = [false, false, false];
    let b_forward = [false, true, false];
    assert_eq!(arrival(&w.map, &none, entry, at(5.0, 9.0)), entry);
    assert_eq!(
        arrival(&w.map, &b_forward, entry, at(5.0, 9.0)),
        w.map.rally_point(B)
    );
    // A target east of the entry: the entry is nearer.
    assert_eq!(arrival(&w.map, &b_forward, entry, at(59.0, 5.0)), entry);
}
