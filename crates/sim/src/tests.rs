//! Tests of the public `Sim` API.

mod abilities;
mod armor;
mod behavior;
mod commander;
mod defense;
pub(crate) mod matchups;
mod objectives;
pub(crate) mod prep;
mod tanks;
mod territory;

use super::*;
use crate::core::ids::DestructibleId;
use crate::core::math::vec2;
use crate::forces::{SquadOrder, SquadRef};
use crate::setup::SquadGroup;
use crate::testing::{TestMap, group, rect, shipped_content_def};

/// 64 × 40 m, with a bridge over a stream at x = 30–34 m.
fn small_map() -> MapDef {
    TestMap::rows(&vec!["...............~~................"; 20])
        .bridge("Bridge", rect(14, 9, 4, 2))
        .build()
}

fn small_setup() -> MissionSetup {
    let moving = SquadGroup {
        order: SquadOrder::MoveTo {
            to: vec2(50.0, 20.0),
        },
        ..group("rifle_squad", vec2(8.0, 20.0), 2)
    };
    MissionSetup::assault(
        vec![moving, group("mg_team", vec2(50.0, 30.0), 1)],
        crate::forces::PerSide {
            defender: vec2(2.0, 20.0),
            attacker: vec2(62.0, 20.0),
        },
        crate::testing::defender_holds_all(&small_map()),
    )
}

fn sim(seed: u64) -> Sim {
    Sim::new(&shipped_content_def(), &small_map(), &small_setup(), seed).unwrap()
}

fn hashes(seed: u64, ticks: usize) -> Vec<u64> {
    let mut sim = sim(seed);
    (0..ticks)
        .map(|_| {
            sim.step(&[]);
            sim.state_hash()
        })
        .collect()
}

#[test]
fn step_advances_the_clock() {
    let mut sim = sim(1);
    sim.step(&[]);
    sim.step(&[]);
    assert_eq!(sim.tick(), Tick(2));
}

#[test]
fn spawns_the_setup() {
    let sim = sim(1);
    assert_eq!(sim.agent_count(), 24);
    assert_eq!(sim.snapshot(View::All).squads().count(), 3);
    assert_eq!(sim.flow_field_count(), 1);
}

#[test]
fn same_seed_gives_same_hash_sequence() {
    let h = hashes(42, 100);
    assert_eq!(h, hashes(42, 100));
    assert!(h.windows(2).all(|w| w[0] != w[1]));
    assert_ne!(hashes(42, 10), hashes(43, 10));
}

#[test]
fn invalid_content_is_rejected_with_every_problem() {
    let mut content = shipped_content_def();
    content.units[0].speed = 0.0;
    content.units[1].movement = "boots".into();
    match Sim::new(&content, &small_map(), &small_setup(), 1) {
        Err(SetupError::Content(problems)) => assert_eq!(problems.len(), 2),
        other => panic!("expected content problems, got {:?}", other.err()),
    }
}

#[test]
fn invalid_setup_is_rejected() {
    let mut setup = small_setup();
    if let Start::Assault { squads } = &mut setup.start {
        squads[1].unit = "hovercraft".into();
    }
    match Sim::new(&shipped_content_def(), &small_map(), &setup, 1) {
        Err(SetupError::Setup(e)) => assert_eq!(e.field, "start.squads[1].unit"),
        other => panic!("expected a setup error, got {:?}", other.err()),
    }
}

#[test]
fn invalid_map_is_rejected_with_every_problem() {
    let mut map = small_map();
    map.cell_size = 0.0;
    map.name = String::new();
    match Sim::new(&shipped_content_def(), &map, &small_setup(), 1) {
        Err(SetupError::Map(problems)) => assert_eq!(problems.len(), 2),
        other => panic!("expected map problems, got {:?}", other.err()),
    }
}

#[test]
fn the_map_and_the_content_are_part_of_the_state_hash() {
    let a = sim(1).state_hash();
    let mut other = small_map();
    other.terrain[5].replace_range(5..6, "T");
    let b = Sim::new(&shipped_content_def(), &other, &small_setup(), 1).unwrap();
    assert_ne!(a, b.state_hash());
    let mut content = shipped_content_def();
    content.movement.classes[0].turn_rate = 4.5;
    let c = Sim::new(&content, &small_map(), &small_setup(), 1).unwrap();
    assert_ne!(a, c.state_hash());
}

#[test]
fn commands_report_back_and_events_are_cleared_every_tick() {
    let mut sim = sim(1);
    let blow = Command::new(Order::DebugDemolish {
        target: DestructibleId(0),
    });
    let out = sim.step(&[blow.clone(), blow.clone()]);
    assert_eq!(
        out.events,
        [
            PresentationEvent::CommandRejected {
                reason: "Bridge is already destroyed".into(),
                command: blow
            },
            PresentationEvent::Demolished {
                target: DestructibleId(0)
            },
            // The blast: the bridge's 4 × 2 cells (8 × 4 m) grown by the margin, shown as
            // the circle around it.
            PresentationEvent::Explosion {
                at: vec2(32.0, 20.0),
                radius: vec2(8.0 + 4.0, 4.0 + 4.0).length() * 0.5,
                from: crate::core::events::Blast::Demolition,
            }
        ]
    );
    let quiet = sim.step(&[]);
    assert!(
        quiet
            .events
            .iter()
            .all(|e| matches!(e, PresentationEvent::Shot { .. })),
        "{quiet:?}"
    );
    assert_eq!(sim.snapshot(View::All).destroyed(), [true]);
}

#[test]
fn a_move_command_changes_the_order_and_the_squad_moves() {
    let mut sim = sim(3);
    let mg = SquadRef {
        index: 3,
        version: 1,
    };
    let to = vec2(50.0, 8.0);
    let out = sim.step(&[Command::new(Order::DebugMoveSquad { squad: mg, to })]);
    assert!(out.events.is_empty(), "{:?}", out.events);
    for _ in 0..400 {
        sim.step(&[]);
    }
    let snapshot = sim.snapshot(View::All);
    let record = snapshot.squads().find(|s| s.squad == mg).unwrap();
    assert_eq!(record.target, to);
    assert_eq!(record.status, crate::behavior::SquadStatus::Arrived);
}

#[test]
fn the_catalog_lists_the_units() {
    let catalog = sim(1).catalog();
    assert_eq!(catalog.units.len(), 10);
    assert_eq!(catalog.units[0].id, "rifle_squad");
}
