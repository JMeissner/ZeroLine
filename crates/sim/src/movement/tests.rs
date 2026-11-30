//! Moving agents: separation, the guard, arriving, wading ashore.

use proptest::prelude::*;

use super::*;
use crate::behavior::SquadStatus;
use crate::core::ids::MovementClassId;
use crate::forces::{Agent, Side, SquadOrder};
use crate::testing::{TestMap, TestWorld, at, rect, step};
use crate::world::World;

const FOOT: MovementClassId = MovementClassId(0);

/// A 12 × 11 river crossing: water in columns 5–6, bridges at rows 1 and 9.
fn two_bridges() -> TestMap {
    TestMap::rows(&[".....~~....."; 11])
        .bridge("North", rect(4, 1, 4, 1))
        .bridge("South", rect(4, 9, 4, 1))
}

#[test]
fn moving_integrates_the_desired_velocity() {
    let mut w = TestWorld::new()
        .squad(
            "soldier",
            Side::Defender,
            SquadOrder::Hold,
            &[at(10.0, 10.0)],
        )
        .build();
    for (_, a) in w.forces.agents.iter_mut() {
        a.desired = vec2(2.0, -1.0);
    }
    move_all(&mut w);
    let a = w.forces.agents.iter().next().unwrap().1;
    assert_eq!(a.prev_pos, at(10.0, 10.0));
    assert!((a.pos - at(10.1, 9.95)).length() < 1e-5);
}

fn move_all(w: &mut World) {
    move_agents(
        &mut w.forces.agents,
        &w.forces.squads,
        &w.behavior.stances,
        &w.spatial,
        &w.flow_fields,
        &w.map,
        &w.content,
    );
    w.spatial.rebuild(w.forces.bodies(&w.content));
}

#[test]
fn overlapping_agents_move_apart_by_their_radii() {
    let mut w = TestWorld::new()
        .squad(
            "soldier",
            Side::Defender,
            SquadOrder::Hold,
            &[
                at(10.0, 10.0),
                at(10.5, 10.0),
                at(30.0, 30.0),
                at(30.0, 30.0),
            ],
        )
        // A jeep (1.5 m) 2 m from a soldier (0.4 m): closer than 0.4 + 1.5 + 0.3.
        .squad("jeep", Side::Defender, SquadOrder::Hold, &[at(12.0, 20.0)])
        .squad(
            "soldier",
            Side::Attacker,
            SquadOrder::Hold,
            &[at(14.0, 20.0)],
        )
        .build();
    move_all(&mut w);
    let pos: Vec<Vec2> = w.forces.agents.iter().map(|(_, a)| a.pos).collect();
    assert!(pos[1].x - pos[0].x > 0.5, "{pos:?}");
    assert!(
        (pos[3] - pos[2]).length() > 0.0,
        "same-spot agents must split"
    );
    assert!(pos[5].x > 14.0 && pos[4].x < 12.0, "{pos:?}");
}

#[test]
fn an_agent_walking_into_water_slides_along_the_bank() {
    let mut w = TestWorld::new()
        .map(TestMap::rows(&["....~~~~"; 6]))
        .squad("soldier", Side::Defender, SquadOrder::Hold, &[at(7.9, 5.0)])
        .build();
    for _ in 0..20 {
        for (_, a) in w.forces.agents.iter_mut() {
            a.desired = vec2(2.0, 1.0);
        }
        move_all(&mut w);
    }
    let a = w.forces.agents.iter().next().unwrap().1;
    assert!(a.pos.x < 8.0, "{:?}", a.pos);
    assert!(a.pos.y > 5.9, "{:?}", a.pos);
}

#[test]
fn a_squad_ordered_across_the_map_arrives_and_settles() {
    let soldiers: Vec<Vec2> = (0u8..8)
        .map(|i| at(19.0 + f32::from(i % 2) * 1.5, 4.0 + f32::from(i / 2) * 1.5))
        .collect();
    let to = at(5.0, 15.0);
    let mut w = TestWorld::new()
        .map(two_bridges().entry("E", at(1.0, 1.0)))
        .tune(|c| c.units[0].squad_size = 8)
        .squad(
            "soldier",
            Side::Attacker,
            SquadOrder::MoveTo { to },
            &soldiers,
        )
        .build();
    for _ in 0..1200 {
        step(&mut w, &[]);
    }
    let summary = crate::testing::summaries(&w);
    let s = summary.values().next().unwrap();
    assert_eq!(s.status, SquadStatus::Arrived);
    let first = w.forces.squads.iter().next().unwrap().0;
    let arrivals = crate::behavior::Arrivals::new(
        &w.forces.squads,
        &crate::behavior::Bearings {
            home: &w.mission.home,
            zones: &w.zones,
            rosters: &w.rosters,
            content: &w.content,
            map: &w.map,
        },
    );
    let arrival = arrivals.slot(first).unwrap().radius;
    assert!((s.centroid - to).length() < arrival, "{:?}", s.centroid);
    // Settled: nobody is still walking.
    for (_, a) in w.forces.agents.iter() {
        assert!((a.pos - a.prev_pos).length() < 0.02, "{a:?}");
    }
}

#[test]
fn a_holding_squad_does_not_drift() {
    // In the open, each soldier's post is where he stands.
    let spots: Vec<Vec2> = (0u8..6)
        .map(|i| at(10.0 + 2.0 * f32::from(i), 10.0))
        .collect();
    let mut w = TestWorld::new()
        .squad("soldier", Side::Defender, SquadOrder::Hold, &spots)
        .build();
    for _ in 0..200 {
        step(&mut w, &[]);
    }
    let now: Vec<Vec2> = w.forces.agents.iter().map(|(_, a)| a.pos).collect();
    assert_eq!(now, spots);
}

/// A 10 × 8 map with a river in columns 4–6.
fn river() -> TestMap {
    TestMap::rows(&["....~~~..."; 8])
}

fn passable(w: &World, a: &Agent) -> bool {
    let unit = w.forces.squads.get(a.squad).unwrap().unit;
    w.map
        .ground_kind_at(a.pos)
        .is_some_and(|k| w.content.class_of(unit).passable(k))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn no_agent_ends_a_tick_on_ground_it_cannot_enter_unless_it_started_there(
        starts in prop::collection::vec((0.0f32..20.0, 0.0f32..16.0, -8.0f32..8.0, -8.0f32..8.0, any::<bool>()), 1..30),
    ) {
        let mut w = TestWorld::new().map(river()).build();
        let soldiers = w.forces.squads.spawn(crate::forces::Squad::new(w.content.unit_id("soldier").unwrap(), Side::Attacker, SquadOrder::Hold));
        let jeeps = w.forces.squads.spawn(crate::forces::Squad::new(w.content.unit_id("jeep").unwrap(), Side::Defender, SquadOrder::Hold));
        for &(x, y, vx, vy, jeep) in &starts {
            let mut agent = Agent::new(if jeep { jeeps } else { soldiers }, at(x, y), 0.0, 100.0);
            agent.desired = vec2(vx, vy);
            w.forces.agents.spawn(agent);
        }
        w.spatial.rebuild(w.forces.bodies(&w.content));
        for _ in 0..100 {
            let before: Vec<bool> = w.forces.agents.iter().map(|(_, a)| passable(&w, a)).collect();
            move_all(&mut w);
            for ((_, a), was) in w.forces.agents.iter().zip(before) {
                prop_assert!(passable(&w, a) || !was, "{a:?} walked onto ground it can't enter");
                prop_assert!(w.map.cell_at(a.pos).is_some(), "{a:?} left the map");
            }
        }
    }

    #[test]
    fn an_agent_in_water_wades_ashore_in_time(x in 8.0f32..14.0, y in 0.5f32..15.5) {
        let mut w = TestWorld::new()
            .map(river())
            .squad("soldier", Side::Defender, SquadOrder::Hold, &[at(x, y)])
            .build();
        // From anywhere in its cell, at most one cell size per step of the escape field.
        let cell = w.map.cell_at(at(x, y)).unwrap();
        let steps = f32::from(w.flow_fields.escape(FOOT).distance(cell));
        let seconds = steps * w.map.cell_size() / w.content.steering().wade_speed + 2.0;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let ticks = (seconds * 20.0) as u32 + 1;
        for _ in 0..ticks {
            step(&mut w, &[]);
        }
        let a = *w.forces.agents.iter().next().unwrap().1;
        prop_assert!(passable(&w, &a), "{a:?} still in the water after {seconds} s");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// No agent ends a tick on a building cell unless it's seated in that building, or it
    /// was already inside (its seat was released, or the building fell) and is walking out.
    #[test]
    fn nobody_walks_into_a_building_without_a_seat(
        plan in prop::collection::vec((0u8..4, 0u32..300), 1..8)
    ) {
        use crate::behavior::Stance;
        use crate::core::ids::DestructibleId;
        use crate::forces::SquadRef;
        use crate::map::Ground;
        use crate::orders::{Command, Order};
        let house = DestructibleId(0);
        let map = TestMap::open(30, 20).building("House", rect(12, 6, 4, 4), 6);
        let mut w = TestWorld::new()
            .map(map)
            .squad(
                "soldier",
                Side::Defender,
                SquadOrder::Garrison { building: house },
                &[at(10.0, 10.0), at(10.0, 14.0), at(12.0, 26.0), at(40.0, 30.0)],
            )
            .squad("soldier", Side::Attacker, SquadOrder::Hold, &[at(58.0, 2.0)])
            .build();
        let squad = SquadRef::of(w.forces.squads.iter().next().unwrap().0);
        let inside = |w: &World, p: Vec2| match w.map.cell_at(p).map(|c| *w.map.ground().get(c)) {
            Some(Ground::Building(b)) => Some(b),
            _ => None,
        };
        for tick in 0..300 {
            let commands: Vec<Command> = plan
                .iter()
                .filter(|(_, t)| *t == tick)
                .map(|&(kind, t)| {
                    Command::new(match kind {
                        0 => Order::DebugGarrison { squad, building: house },
                        1 => Order::DebugMoveSquad {
                            squad,
                            to: [at(5.0, 5.0), at(50.0, 30.0), at(20.0, 35.0)][t as usize % 3],
                        },
                        2 => Order::DebugAssault { squad, to: at(50.0, 20.0) },
                        _ => Order::DebugDemolish { target: house },
                    })
                })
                .collect();
            step(&mut w, &commands);
            for (id, a) in w.forces.agents.iter() {
                let Some(b) = inside(&w, a.pos) else { continue };
                let seated = matches!(
                    w.behavior.stances.get(id),
                    Stance::Seated { building, .. } if building == b
                );
                let leaving = inside(&w, a.prev_pos).is_some();
                prop_assert!(seated || leaving, "{id:?} at {:?} (from {:?}) on tick {tick}", a.pos, a.prev_pos);
            }
        }
    }
}
