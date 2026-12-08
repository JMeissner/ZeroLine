use super::*;
use crate::combat::Aim;
use crate::core::clock::Tick;
use crate::core::math::PI;
use crate::forces::SquadOrder;
use crate::output::snapshot::AgentRecord;
use crate::testing::{TestWorld, at};
use crate::world::World;

#[test]
fn an_angle_is_a_fraction_of_a_turn() {
    assert_eq!(angle_word(0.0), 0);
    assert_eq!(angle_word(PI), 32768);
    assert_eq!(angle_word(PI / 2.0), 16384);
    // Just short of a full turn rounds to a full turn, which wraps to 0.
    assert_eq!(angle_word(TAU - 1e-6), 0);
    // Negative and over-a-turn angles wrap.
    assert_eq!(angle_word(-PI / 2.0), 49152);
    assert_eq!(angle_word(TAU + PI), 32768);
}

/// A jeep facing east at (10, 25), and an enemy soldier 10 m south of it.
fn jeep_and_soldier() -> (World, AgentId, AgentId) {
    let mut w = TestWorld::new()
        .squad("jeep", Side::Defender, SquadOrder::Hold, &[at(10.0, 25.0)])
        .squad(
            "soldier",
            Side::Attacker,
            SquadOrder::Hold,
            &[at(10.0, 35.0)],
        )
        .build();
    let ids: Vec<AgentId> = w.forces.agents.iter().map(|(id, _)| id).collect();
    w.forces.agents.get_mut(ids[0]).unwrap().heading = 0.0;
    (w, ids[0], ids[1])
}

fn jeep_record(w: &World) -> AgentRecord {
    crate::output::snapshot(w, View::All)
        .agents()
        .next()
        .unwrap()
}

#[test]
fn an_engaging_agent_points_at_its_target_and_otherwise_ahead() {
    let (mut w, jeep, soldier) = jeep_and_soldier();
    let r = jeep_record(&w);
    assert!(r.heading.abs() < 1e-6, "{}", r.heading);
    assert_eq!(r.bearing, r.heading);

    let engaging = Aim::Engaging {
        target: soldier,
        next_shot: Tick(0),
    };
    w.combat.aim_for_test(jeep, engaging);
    let r = jeep_record(&w);
    assert!(r.heading.abs() < 1e-6, "{}", r.heading);
    assert!((r.bearing - PI / 2.0).abs() < 1e-3, "{}", r.bearing);

    // Its target gone: ahead again.
    w.forces.agents.remove(soldier);
    let r = jeep_record(&w);
    assert_eq!(r.bearing, r.heading);
}

#[test]
fn a_soldiers_record_says_whether_his_weapon_is_set_up() {
    assert_eq!(mount(None, Tick(50)), Mount::None);
    assert_eq!(mount(Some(Tick(60)), Tick(50)), Mount::SettingUp);
    assert_eq!(mount(Some(Tick(60)), Tick(60)), Mount::SetUp);
    let mut w = TestWorld::shipped()
        .squad(
            "mortar_team",
            Side::Defender,
            SquadOrder::Hold,
            &[at(10.0, 25.0), at(12.0, 25.0), at(14.0, 25.0)],
        )
        .build();
    let gunner = w.forces.agents.iter().next().unwrap().0;
    w.combat.mount_for_test(gunner, Tick(100));
    let mounts = |w: &World| -> Vec<Mount> {
        crate::output::snapshot(w, View::All)
            .agents()
            .map(|a| a.mount)
            .collect()
    };
    assert_eq!(mounts(&w), [Mount::SettingUp, Mount::None, Mount::None]);
    w.clock = Tick(100);
    assert_eq!(mounts(&w), [Mount::SetUp, Mount::None, Mount::None]);
}
