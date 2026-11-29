//! Tests of vision through the full tick: refresh timing, hills, map changes.

use super::*;
use crate::core::events::Demolish;
use crate::core::ids::DestructibleId;
use crate::core::math::vec2;
use crate::forces::SquadOrder;
use crate::testing::{TestMap, TestWorld, at, rect, step};
use crate::world::World;

/// A defender at (2, 20), behind a house at x = 16–20 m (out of reach of its blast);
/// open ground east of the house.
fn behind_a_house() -> World {
    let map = TestMap::open(60, 20).building("House", rect(8, 6, 2, 8), 2);
    TestWorld::shipped()
        .map(map)
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &[at(2.0, 20.0)],
        )
        .build()
}

/// Moves the world's only agent to `to` (the roster follows at the end of the next tick).
fn teleport(w: &mut World, to: Vec2) {
    let (_, a) = w.forces.agents.iter_mut().next().unwrap();
    a.pos = to;
    a.prev_pos = to;
    w.rosters.rebuild(&w.forces.agents);
}

/// How many ticks until `sees(side, at)` is `want`, up to `limit`.
fn ticks_until(w: &mut World, at: Vec2, want: bool, limit: u32) -> Option<u32> {
    (0..=limit).find(|_| {
        let seen = w.vision.sees(Side::Defender, at);
        if seen != want {
            step(w, &[]);
        }
        seen == want
    })
}

#[test]
fn the_first_tick_already_has_fog() {
    let w = behind_a_house();
    assert!(w.vision.sees(Side::Defender, at(10.0, 25.0)));
    assert!(
        !w.vision.sees(Side::Defender, at(60.0, 20.0)),
        "behind the house"
    );
    assert!(
        !w.vision.sees(Side::Attacker, at(10.0, 20.0)),
        "nobody else looks"
    );
}

#[test]
fn stepping_out_shows_the_ground_within_a_period_and_stepping_back_hides_it_within_two() {
    let mut w = behind_a_house();
    let far = at(60.0, 20.0);
    teleport(&mut w, at(10.0, 4.0));
    let shown = ticks_until(&mut w, far, true, 20).expect("seen once out of cover");
    assert!(shown <= VISION_PERIOD, "{shown}");
    teleport(&mut w, at(10.0, 20.0));
    let hidden = ticks_until(&mut w, far, false, 20).expect("hidden again");
    assert!(hidden <= 2 * VISION_PERIOD, "{hidden}");
}

#[test]
fn a_hill_extends_sight() {
    // A strip 280 m long; the eye stands at its west end, on a hill or on open ground.
    let hill = format!("{}{}", "^".repeat(4), ".".repeat(136));
    let flat = ".".repeat(140);
    let point = vec2(160.0, 5.0);
    let sees = |row: &str| {
        let w = TestWorld::shipped()
            .map(TestMap::rows(&[row; 5]))
            .squad(
                "rifle_squad",
                Side::Defender,
                SquadOrder::Hold,
                &[at(3.0, 5.0)],
            )
            .build();
        w.vision.sees(Side::Defender, point)
    };
    // Rifle squads see 140 m; ×1.25 on a hill is 175 m.
    assert!(!sees(&flat));
    assert!(sees(&hill));
}

#[test]
fn a_blown_building_stops_blocking_sight() {
    let mut w = behind_a_house();
    let far = at(60.0, 20.0);
    w.events.demolish.push(Demolish {
        target: DestructibleId(0),
    });
    let shown = ticks_until(&mut w, far, true, 20).expect("seen through the rubble");
    assert!(shown <= VISION_PERIOD, "{shown}");
}

#[test]
fn the_same_world_gives_the_same_fog() {
    let run = || {
        let mut w = behind_a_house();
        teleport(&mut w, at(30.0, 30.0));
        for _ in 0..9 {
            step(&mut w, &[]);
        }
        w.vision.fog(Side::Defender).current.clone()
    };
    let fog = run();
    assert_eq!(fog, run());
    assert!(fog.count() > 100);
}

#[test]
fn a_soldier_seated_on_a_wall_sees_out_of_it_and_not_through_the_house() {
    use crate::behavior::Stance;
    // A house over x = 40–64 m; a soldier seated on its east wall.
    let map = TestMap::open(60, 20).building("House", rect(20, 6, 12, 8), 12);
    let mut w = TestWorld::shipped()
        .map(map)
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Garrison {
                building: DestructibleId(0),
            },
            &[at(63.0, 20.0)],
        )
        .build();
    let id = w.forces.agents.iter().next().unwrap().0;
    let seats = w.map.seats(DestructibleId(0)).to_vec();
    let east = seats
        .iter()
        .position(|c| c.x == 31 && (8..=11).contains(&c.y))
        .unwrap();
    w.behavior.stances.insert_for_test(
        id,
        Stance::Seated {
            building: DestructibleId(0),
            seat: u8::try_from(east).unwrap(),
        },
    );
    crate::testing::refresh(&mut w);
    assert!(w.vision.sees(Side::Defender, at(90.0, 20.0)), "east");
    assert!(!w.vision.sees(Side::Defender, at(20.0, 20.0)), "west");
}
