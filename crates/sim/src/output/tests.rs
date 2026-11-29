use super::*;
use crate::behavior::{SquadStatus, summarize};
use crate::core::clock::Tick;
use crate::core::ids::DestructibleId;
use crate::forces::Side;
use crate::orders::{Command, Order};
use crate::testing::{TestMap, TestWorld, at, rect};

/// Two squads: an attacking soldier moving to (20, 10), two holding defenders; one bridge.
fn world() -> World {
    let map = TestMap::rows(&["..~~........"; 6]).bridge("B", rect(1, 2, 4, 1));
    let mut w = TestWorld::new()
        .map(map)
        .squad(
            "soldier",
            Side::Attacker,
            SquadOrder::MoveTo { to: at(20.0, 10.0) },
            &[at(1.0, 2.0)],
        )
        .squad(
            "jeep",
            Side::Defender,
            SquadOrder::Hold,
            &[at(-1.0, 0.25), at(1.0, 0.25)],
        )
        .build();
    // Give the first agent a position different from its previous one.
    let (_, a) = w.forces.agents.iter_mut().next().unwrap();
    a.pos = at(1.5, 2.5);
    w
}

fn snapshot(w: &World) -> Snapshot {
    let s = summarize(
        &w.forces.agents,
        &w.forces.squads,
        &w.flow_fields,
        &w.map,
        &w.content,
    );
    pack(Tick(7), &w.forces, &s, &w.map)
}

#[test]
#[rustfmt::skip]
fn packs_the_documented_bytes() {
    let bytes = snapshot(&world()).into_bytes();
    let w = |v: u32| v.to_le_bytes().to_vec();
    let f = |v: f32| v.to_le_bytes().to_vec();
    let expected: Vec<u8> = [
        // header: version 2, tick 7, 3 agents, 2 squads, 1 destructible
        w(2), w(7), w(3), w(2), w(1),
        // agent 0: prev (1, 2), pos (1.5, 2.5), attacker, squad slot 1
        f(1.0), f(2.0), f(1.5), f(2.5), w(1 | (1 << 16)),
        // agents 1 and 2: defenders in squad slot 2
        f(-1.0), f(0.25), f(-1.0), f(0.25), w(2 << 16),
        f(1.0), f(0.25), f(1.0), f(0.25), w(2 << 16),
        // squad 1: ref (1, 1), unit 0, attacker, moving; centroid (1.5, 2.5), target (20, 10)
        w(1), w(1), w((1 << 16) | (1 << 24)), f(1.5), f(2.5), f(20.0), f(10.0),
        // squad 2: ref (2, 1), unit 1, defender, holding; target = centroid (0, 0.25)
        w(2), w(1), w(1), f(0.0), f(0.25), f(0.0), f(0.25),
        // the bridge, intact
        w(0),
    ]
    .concat();
    assert_eq!(bytes, expected);
}

#[test]
fn layout_matches_what_pack_writes() {
    let l = SnapshotLayout::CURRENT;
    let s = snapshot(&world());
    let bytes = s.as_bytes();
    assert_eq!(
        bytes.len(),
        (l.header.bytes + 3 * l.agent.stride + 2 * l.squad.stride + l.destructible.stride) as usize
    );
    let word =
        |at: u32| u32::from_le_bytes(bytes[at as usize..at as usize + 4].try_into().unwrap());
    assert_eq!(word(l.header.version), l.version);
    assert_eq!(word(l.header.squad_count), 2);
    let second_squad = l.header.bytes + 3 * l.agent.stride + l.squad.stride;
    assert_eq!(word(second_squad + l.squad.index), 2);
    assert!((f32::from_bits(word(second_squad + l.squad.centroid_y)) - 0.25).abs() < 1e-6);

    // The reader agrees.
    assert_eq!(s.tick(), 7);
    let agents: Vec<AgentRecord> = s.agents().collect();
    assert_eq!(agents[0].pos, at(1.5, 2.5));
    assert_eq!(agents[2].squad_slot, 2);
    assert_eq!(side_of(agents[2].side), Some(Side::Defender));
    let squads: Vec<SquadRecord> = s.squads().collect();
    assert_eq!(squads[0].status, SquadStatus::Moving);
    assert_eq!(squads[1].unit, 1);
    assert_eq!(s.destroyed(), [false]);
}

#[test]
fn tick_output_serializes_to_tagged_json() {
    let command = Command::new(Order::DebugDemolish {
        target: DestructibleId(4),
    });
    let out = TickOutput {
        events: vec![
            PresentationEvent::CommandRejected {
                reason: "no such destructible: 4".into(),
                command,
            },
            PresentationEvent::Demolished {
                target: DestructibleId(1),
            },
        ],
    };
    assert_eq!(
        serde_json::to_string(&out).unwrap(),
        concat!(
            r#"{"events":[{"kind":"commandRejected","reason":"no such destructible: 4","#,
            r#""command":{"player":0,"order":{"kind":"debugDemolish","target":4}}},"#,
            r#"{"kind":"demolished","target":1}]}"#
        )
    );
}

#[test]
fn collect_clears_every_queue() {
    let mut w = world();
    w.events.out.push(PresentationEvent::Demolished {
        target: DestructibleId(0),
    });
    w.events.demolish.push(crate::core::events::Demolish {
        target: DestructibleId(0),
    });
    assert_eq!(collect(&mut w.events).events.len(), 1);
    assert!(w.events.out.is_empty() && w.events.demolish.is_empty());
}

#[test]
fn derived_stores_are_not_hashed() {
    let mut w = world();
    let before = state_hash(&w);
    w.spatial.rebuild(std::iter::empty());
    w.flow_fields = crate::movement::FlowFields::new(&w.content, &w.map);
    assert_eq!(before, state_hash(&w));
    let first = w.forces.squads.iter().next().map(|(id, _)| id).unwrap();
    w.forces.squads.get_mut(first).unwrap().order = SquadOrder::Hold;
    assert_ne!(before, state_hash(&w));
}
