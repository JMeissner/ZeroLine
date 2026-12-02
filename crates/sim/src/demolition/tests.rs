use super::*;
use crate::behavior::SquadState;
use crate::core::clock::Tick;
use crate::core::ids::SquadId;
use crate::core::math::Vec2;
use crate::forces::Side;
use crate::territory::Rally;
use crate::testing::{TestMap, TestWorld, at, rect, refresh};
use crate::world::World;

const NORTH: DestructibleId = DestructibleId(0);
const SOUTH: DestructibleId = DestructibleId(1);

/// 60 × 40 m, a river at x = 28–32 m, *North* bridge at y = 6–8 m, *South* at y = 30–32 m.
fn map() -> TestMap {
    let row = "..............~~..............";
    TestMap::rows(&[row; 20])
        .bridge("North", rect(13, 3, 4, 1))
        .bridge("South", rect(13, 15, 4, 1))
}

/// `n` soldiers standing just west of North bridge.
fn near_north(n: usize) -> Vec<Vec2> {
    (0..u8::try_from(n).unwrap())
        .map(|i| at(22.0 + 0.8 * f32::from(i % 3), 5.0 + 1.5 * f32::from(i / 3)))
        .collect()
}

fn world(unit: &str, bridge: DestructibleId, soldiers: &[Vec2]) -> TestWorld {
    TestWorld::shipped().map(map()).squad(
        unit,
        Side::Defender,
        SquadOrder::Wire { bridge },
        soldiers,
    )
}

fn run(w: &mut World, ticks: u32) -> Vec<PresentationEvent> {
    let mut out = EventQueue::default();
    for _ in 0..ticks {
        wire(
            &mut w.charges,
            &Reads {
                squads: &w.forces.squads,
                rosters: &w.rosters,
                agents: &w.forces.agents,
                map: &w.map,
                content: &w.content,
                phase: w.phase,
            },
            &mut out,
        );
    }
    out.drain().collect()
}

fn needed(w: &World) -> u32 {
    w.content.combat().wire.work.0
}

fn squad(w: &World) -> SquadId {
    w.forces.squads.iter().next().unwrap().0
}

#[test]
fn a_full_squad_of_engineers_wires_a_bridge_in_work_over_six_seconds() {
    let mut w = world("engineers", NORTH, &near_north(6)).build();
    let ticks = needed(&w) / 6;
    assert_eq!(run(&mut w, ticks - 1), []);
    let rules = w.content.combat().wire;
    assert!(!w.charges.wired(Side::Defender, NORTH, &rules));
    assert_eq!(
        run(&mut w, 1),
        [PresentationEvent::Wired {
            bridge: NORTH,
            side: Side::Defender
        }]
    );
    assert!(w.charges.wired(Side::Defender, NORTH, &rules));
    assert!(!w.charges.wired(Side::Attacker, NORTH, &rules));
    assert_eq!(w.charges.work(Side::Defender, SOUTH), Duration(0));
    // Once wired, more work changes nothing anyone sees.
    assert_eq!(run(&mut w, 5), []);
}

#[test]
fn half_a_squad_takes_twice_as_long() {
    let mut w = world("engineers", NORTH, &near_north(3)).build();
    let ticks = needed(&w) / 3;
    assert_eq!(run(&mut w, ticks - 1), []);
    assert_eq!(run(&mut w, 1).len(), 1);
}

#[test]
fn no_work_in_prep_pinned_shaken_out_of_reach_by_riflemen_or_on_another_bridge() {
    let none = |mut w: World| {
        run(&mut w, 100);
        assert_eq!(w.charges.work(Side::Defender, NORTH), Duration(0));
        assert_eq!(w.charges.work(Side::Defender, SOUTH), Duration(0));
    };
    none(
        world("engineers", NORTH, &near_north(6))
            .prep(1000, rect(0, 0, 10, 10))
            .build(),
    );
    let mut pinned = world("engineers", NORTH, &near_north(6)).build();
    for (_, a) in pinned.forces.agents.iter_mut() {
        a.suppression = 1.0;
    }
    none(pinned);
    for state in [
        SquadState::FallingBack {
            since: Tick(0),
            to: Rally::Home,
        },
        SquadState::Routed {
            since: Tick(0),
            to: Rally::Home,
        },
    ] {
        let mut w = world("engineers", NORTH, &near_north(6)).build();
        let id = squad(&w);
        w.forces.squads.get_mut(id).unwrap().state = state;
        none(w);
    }
    none(world("engineers", NORTH, &[at(2.0, 20.0), at(3.0, 20.0)]).build());
    none(world("rifle_squad", NORTH, &near_north(6)).build());
    let mut elsewhere = world("engineers", SOUTH, &near_north(6)).build();
    run(&mut elsewhere, 100);
    assert_eq!(elsewhere.charges.work(Side::Defender, NORTH), Duration(0));
    assert_eq!(elsewhere.charges.work(Side::Defender, SOUTH), Duration(0));
}

#[test]
fn work_stays_when_the_engineers_die_and_the_next_squad_finishes_it() {
    let mut w = world("engineers", NORTH, &near_north(6)).build();
    let half = needed(&w) / 12;
    run(&mut w, half);
    let done = w.charges.work(Side::Defender, NORTH);
    assert_eq!(done, Duration(half * 6));
    let first = squad(&w);
    let members: Vec<_> = w
        .forces
        .agents
        .iter()
        .filter(|(_, a)| a.squad == first)
        .map(|(id, _)| id)
        .collect();
    for id in members {
        w.forces.agents.remove(id);
    }
    w.forces.squads.remove(first);
    refresh(&mut w);
    run(&mut w, 50);
    assert_eq!(w.charges.work(Side::Defender, NORTH), done);
    let unit = w.content.unit_id("engineers").unwrap();
    let second = w.forces.squads.spawn(crate::forces::Squad::new(
        unit,
        Side::Defender,
        SquadOrder::Wire { bridge: NORTH },
    ));
    for p in near_north(6) {
        w.forces
            .agents
            .spawn(crate::forces::Agent::new(second, p, 0.0, 100.0));
    }
    refresh(&mut w);
    assert_eq!(run(&mut w, half - 1), []);
    assert_eq!(run(&mut w, 1).len(), 1);
}

#[test]
fn a_destroyed_bridge_takes_no_more_work() {
    let mut w = world("engineers", NORTH, &near_north(6)).build();
    run(&mut w, 10);
    let mut requests = EventQueue::default();
    requests.push(crate::core::events::Demolish { target: NORTH });
    crate::map::demolish(
        &mut w.map,
        &w.content,
        &requests,
        &mut EventQueue::default(),
        &mut EventQueue::default(),
        &mut EventQueue::default(),
        &mut EventQueue::default(),
    );
    run(&mut w, 10);
    assert_eq!(w.charges.work(Side::Defender, NORTH), Duration(60));
}

#[test]
fn the_engineers_who_wired_a_bridge_live_through_blowing_it_and_a_squad_on_it_does_not() {
    use crate::orders::{Command, Order};
    use crate::testing::step;
    // The engineers walk to the wiring spot west of North bridge (x = 26–34 m) and wire
    // it; a rifle squad stands on it.
    let on_bridge: Vec<Vec2> = (0..5u8)
        .map(|i| at(27.0 + 1.5 * f32::from(i), 7.0))
        .collect();
    let mut w = world("engineers", NORTH, &near_north(6))
        .squad("rifle_squad", Side::Defender, SquadOrder::Hold, &on_bridge)
        .build();
    let engineers = squad(&w);
    let mut wired = false;
    // The walk to the spot, then the work.
    for _ in 0..20 * 30 + needed(&w) / 6 {
        let out = step(&mut w, &[]);
        if out
            .events
            .iter()
            .any(|e| matches!(e, PresentationEvent::Wired { .. }))
        {
            wired = true;
            break;
        }
    }
    assert!(wired, "never wired");
    let out = step(&mut w, &[Command::new(Order::Blow { bridge: NORTH })]);
    assert!(
        out.events
            .iter()
            .any(|e| matches!(e, PresentationEvent::Demolished { .. })),
        "{:?}",
        out.events
    );
    assert_eq!(w.forces.agents.of_squad(engineers).count(), 6);
    assert_eq!(w.forces.squads.len(), 1, "the squad on the bridge is gone");
}
