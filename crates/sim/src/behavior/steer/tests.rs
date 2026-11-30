use super::*;
use crate::behavior::SquadState;
use crate::core::clock::Tick;
use crate::core::math::{PI, vec2};
use crate::forces::{Side, SquadOrder};
use crate::testing::{TestMap, TestWorld, at};
use crate::world::World;

fn steer_once(w: &mut World) {
    steer(
        &mut w.forces.agents,
        &w.forces.squads,
        &w.behavior.stances,
        &w.flow_fields,
        &w.map,
        &w.content,
        &w.mission.home,
        &w.zones,
        &w.rosters,
    );
}

fn desired_after(w: &mut World, ticks: u32) -> Vec2 {
    for _ in 0..ticks {
        steer_once(w);
    }
    w.forces.agents.iter().next().unwrap().1.desired
}

fn set_state(w: &mut World, state: SquadState) {
    let id = w.forces.squads.iter().next().unwrap().0;
    w.forces.squads.get_mut(id).unwrap().state = state;
    crate::movement::flow_fields::update(
        &mut w.flow_fields,
        &w.map,
        &w.content,
        &w.forces.squads,
        &w.mission.home,
        &w.zones,
        &crate::core::events::EventQueue::default(),
    );
}

fn suppress(w: &mut World, suppression: Scalar) {
    for (_, a) in w.forces.agents.iter_mut() {
        a.suppression = suppression;
    }
}

#[test]
fn speed_follows_the_ground_cost() {
    // A foot soldier facing east, ordered east, on road and in forest.
    let map = TestMap::rows(&["======================", "TTTTTTTTTTTTTTTTTTTTTT"]);
    let to = SquadOrder::MoveTo { to: at(43.0, 1.0) };
    let mut road = TestWorld::new()
        .map(map)
        .squad("soldier", Side::Attacker, to, &[at(3.0, 1.0)])
        .build();
    let speed = desired_after(&mut road, 1).length();
    assert!((speed - 2.0).abs() < 1e-3, "{speed}");

    let to = SquadOrder::MoveTo { to: at(43.0, 3.0) };
    let mut forest = TestWorld::new()
        .map(TestMap::rows(&[
            "TTTTTTTTTTTTTTTTTTTTTT",
            "TTTTTTTTTTTTTTTTTTTTTT",
        ]))
        .squad("soldier", Side::Attacker, to, &[at(3.0, 3.0)])
        .build();
    let speed = desired_after(&mut forest, 1).length();
    assert!((speed - 2.0 / 1.4).abs() < 1e-3, "{speed}");
}

#[test]
fn heading_turns_at_the_limited_rate() {
    // Facing east (heading 0), ordered west: a half turn at 4 rad/s takes ~0.8 s.
    let to = SquadOrder::MoveTo { to: at(2.0, 25.0) };
    let mut w = TestWorld::new()
        .squad("soldier", Side::Attacker, to, &[at(40.0, 25.0)])
        .build();
    desired_after(&mut w, 1);
    let heading = w.forces.agents.iter().next().unwrap().1.heading;
    let step = w.content.steering().turn_rate * TICK_SECONDS;
    assert!(angle_diff(0.0, heading).abs() - step < 1e-5, "{heading}");
    desired_after(&mut w, 20);
    let heading = w.forces.agents.iter().next().unwrap().1.heading;
    assert!(angle_diff(heading, PI).abs() < 1e-3, "{heading}");
}

#[test]
fn holding_agents_want_nothing() {
    let mut w = TestWorld::new()
        .squad(
            "soldier",
            Side::Defender,
            SquadOrder::Hold,
            &[at(10.0, 10.0)],
        )
        .build();
    assert_eq!(desired_after(&mut w, 3), Vec2::ZERO);
}

#[test]
fn stranded_agents_wade_to_the_nearest_bank() {
    // A soldier in the river, one cell from the west bank.
    let mut w = TestWorld::new()
        .map(TestMap::rows(&["..~~~~..", "..~~~~..", "..~~~~.."]))
        .squad("soldier", Side::Defender, SquadOrder::Hold, &[at(5.0, 3.0)])
        .build();
    // Face west already, so turning doesn't slow it.
    for (_, a) in w.forces.agents.iter_mut() {
        a.heading = PI;
    }
    let want = desired_after(&mut w, 1);
    let wade = w.content.steering().wade_speed;
    assert!((want - vec2(-wade, 0.0)).length() < 1e-4, "{want:?}");
}

#[test]
fn a_pinned_soldier_stands_still_unless_his_squad_runs() {
    // Ordered east, facing east, pinned.
    let to = SquadOrder::MoveTo { to: at(45.0, 25.0) };
    let mut w = TestWorld::new()
        .squad("soldier", Side::Attacker, to, &[at(10.0, 25.0)])
        .build();
    suppress(&mut w, 0.9);
    assert_eq!(desired_after(&mut w, 1), Vec2::ZERO);
    // Routed: it runs to the attackers' home at the east edge, at rout speed,
    // ignoring the suppression slowdown.
    set_state(
        &mut w,
        SquadState::Routed {
            since: Tick(0),
            to: crate::territory::Rally::Home,
        },
    );
    let want = desired_after(&mut w, 1);
    let run = 2.0 * w.content.behavior().rout_speed;
    assert!((want.length() - run).abs() < 1e-3, "{want:?}");
    assert!(want.x > 0.0);
}

#[test]
fn a_suppressed_soldier_slows_down() {
    let to = SquadOrder::MoveTo { to: at(45.0, 25.0) };
    let mut w = TestWorld::new()
        .squad("soldier", Side::Attacker, to, &[at(10.0, 25.0)])
        .build();
    suppress(&mut w, 0.4);
    let speed = desired_after(&mut w, 1).length();
    let slowed = 2.0 * (1.0 - w.content.combat().suppression.speed * 0.4);
    assert!((speed - slowed).abs() < 1e-3, "{speed}");
}

#[test]
fn a_posted_soldier_walks_to_his_post_and_stops_there() {
    let mut w = TestWorld::new()
        .squad(
            "soldier",
            Side::Defender,
            SquadOrder::Hold,
            &[at(10.0, 25.0)],
        )
        .build();
    let id = w.forces.agents.iter().next().unwrap().0;
    let post = at(17.0, 25.0); // 7 m east
    w.behavior.stances = Stances::default();
    w.behavior
        .stances
        .insert_for_test(id, Stance::Posted { post });
    for _ in 0..200 {
        steer_once(&mut w);
        let a = w.forces.agents.get_mut(id).unwrap();
        a.pos += a.desired * TICK_SECONDS;
    }
    let a = w.forces.agents.get(id).unwrap();
    assert!((a.pos - at(17.0, 25.0)).length() < 0.1, "{:?}", a.pos);
    assert!(a.desired.length() < 0.1);
}
