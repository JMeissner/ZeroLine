//! Barbed wire under a vehicle, under infantry, and under a shell.

use crate::core::events::{Blast, BlastArea, EventQueue, Explosion};
use crate::core::math::vec2;
use crate::forces::{Side, SquadOrder};
use crate::map::GroundKind;
use crate::testing::{TestMap, TestWorld, place, step};
use crate::world::World;

/// An open strip 40 cells (80 m) long and 10 high, with a band of barbed wire across it at
/// x 20–23 (one 4-cell piece per row), and one squad of `unit` driving east through it.
fn world(unit: &str) -> World {
    let mut w = TestWorld::shipped()
        .map(TestMap::open(40, 10))
        .squad(
            unit,
            Side::Attacker,
            SquadOrder::Assault {
                to: vec2(75.0, 9.0),
            },
            &[vec2(5.0, 9.0)],
        )
        .build();
    for y in 0..10 {
        place(&mut w, "barbed_wire", Side::Defender, 20, y);
    }
    w
}

fn wire_pieces(w: &World) -> usize {
    w.map.structures().len()
}

fn wire_at(w: &World, x: f32, y: f32) -> bool {
    w.map.ground_kind_at(vec2(x, y)) == Some(GroundKind::BarbedWire)
}

#[test]
fn a_vehicle_flattens_the_wire_it_drives_over_and_only_that() {
    let mut w = world("humvee");
    assert_eq!(wire_pieces(&w), 10);
    for _ in 0..30 * 20 {
        step(&mut w, &[]);
    }
    let humvee = w.forces.agents.iter().next().unwrap().1.pos;
    assert!(humvee.x > 50.0, "it drove through: {humvee:?}");
    // The piece on its row (y 9 m: row 4) is gone; most of the band still stands.
    assert!(!wire_at(&w, 41.0, 9.0));
    assert!(wire_pieces(&w) >= 7, "{} pieces left", wire_pieces(&w));
    assert!(wire_at(&w, 41.0, 1.0));
}

#[test]
fn infantry_crawls_through_the_wire_and_leaves_it_standing() {
    let mut w = world("rifle_squad");
    for _ in 0..30 * 20 {
        step(&mut w, &[]);
    }
    assert_eq!(wire_pieces(&w), 10);
    // Five times the cost: on foot it hasn't got far past the band yet.
    let soldier = w.forces.agents.iter().next().unwrap().1.pos;
    assert!(soldier.x < 60.0, "{soldier:?}");
}

#[test]
fn a_shell_cuts_the_wire() {
    let mut w = world("rifle_squad");
    let mut explosions = EventQueue::default();
    explosions.push(Explosion {
        area: BlastArea::Circle {
            at: vec2(42.0, 9.0),
            radius: 2.0,
        },
        damage: 0.0,
        suppression: 0.0,
        structure_damage: 50.0,
        from: Blast::Demolition,
    });
    crate::map::demolish(
        &mut w.map,
        &w.content,
        &EventQueue::default(),
        &mut EventQueue::default(),
        &mut explosions,
        &mut EventQueue::default(),
        &mut EventQueue::default(),
    );
    assert!(!wire_at(&w, 41.0, 9.0));
    assert!(wire_at(&w, 41.0, 1.0));
}
