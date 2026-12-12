use super::*;
use crate::behavior::SquadStatus;
use crate::core::clock::Tick;
use crate::core::ids::DestructibleId;
use crate::forces::{Side, SquadOrder};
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
    snapshot_for(w, View::All)
}

fn snapshot_for(w: &World, view: View) -> Snapshot {
    let mut w = w.clone();
    w.clock = Tick(7);
    super::snapshot(&w, view)
}

#[test]
#[rustfmt::skip]
fn packs_the_documented_bytes() {
    let bytes = snapshot(&world()).into_bytes();
    let w = |v: u32| v.to_le_bytes().to_vec();
    let f = |v: f32| v.to_le_bytes().to_vec();
    let expected: Vec<u8> = [
        // header: version 17, tick 7, 3 agents, 2 squads, 1 destructible, view all, no fog,
        // the assault, no Supplies, no zones, no structures, 1 sector, no momentum, no waves
        // (0 of 0, none coming), quiet (no intel, at the origin); nothing earned, no
        // abilities, strikes or effects; no objective, no clock; nothing incoming, no marks,
        // no aircraft, no assets; nothing spent, nothing to recruit
        w(17), w(7), w(3), w(2), w(1), w(255), w(0), w(1), w(0), w(0), w(0),
        w(1), w(0), w(0), w(0), w(u32::MAX), w(0), f(0.0), f(0.0),
        w(0), w(0), w(0), w(0), w(0), w(u32::MAX), w(0), w(0), w(0), w(0), w(0), w(0),
        // agent 0: prev (1, 2), pos (1.5, 2.5), attacker, squad slot 1, facing east with
        // nothing to aim at
        f(1.0), f(2.0), f(1.5), f(2.5), w(1 | (1 << 16)), w(0),
        // agents 1 and 2: defenders in squad slot 2
        f(-1.0), f(0.25), f(-1.0), f(0.25), w(2 << 16), w(0),
        f(1.0), f(0.25), f(1.0), f(0.25), w(2 << 16), w(0),
        // squad 1: ref (1, 1), unit 0, attacker, moving, 1 alive, calm, full morale;
        // centroid (1.5, 2.5), target (20, 10); no post
        w(1), w(1), w((1 << 16) | (1 << 24)), w(1 | (255 << 24)), f(1.5), f(2.5), f(20.0), f(10.0), w(0),
        // squad 2: ref (2, 1), unit 1, defender, holding, 2 alive; target = centroid (0, 0.25)
        w(2), w(1), w(1), w(2 | (255 << 24)), f(0.0), f(0.25), f(0.0), f(0.25), w(0),
        // the bridge, intact, held by nobody
        w(255 << 8),
        // the one sector: the defender's, no capture, contested, supplied, not forward
        w((1 << 16) | (1 << 17)),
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
        (l.header.bytes
            + 3 * l.agent.stride
            + 2 * l.squad.stride
            + l.destructible.stride
            + l.sector.stride) as usize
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
    assert_eq!(squads[1].alive, 2);
    assert_eq!(s.view(), View::All);
    assert_eq!(s.fog(), Vec::<u32>::new());
    let sectors: Vec<SectorRecord> = s.sectors().collect();
    assert_eq!(
        sectors,
        [SectorRecord {
            holder: Side::Defender,
            capture: 0,
            contested: true,
            supplied: true,
            forward: false,
        }]
    );
    assert_eq!(s.momentum(), 0);
    assert_eq!(s.waves(), (0, 0));
    assert_eq!(s.next_wave(), None);
}

/// A defender looks east along a strip; a wall of forest hides the far end.
fn fogged() -> World {
    let map = TestMap::rows(&["..........TTTT..........", "..........TTTT.........."]);
    TestWorld::new()
        .map(map)
        .squad("soldier", Side::Defender, SquadOrder::Hold, &[at(3.0, 2.0)])
        // Seen: in the open, in front of the wood.
        .squad(
            "soldier",
            Side::Attacker,
            SquadOrder::Hold,
            &[at(15.0, 2.0)],
        )
        // Half seen: one soldier in front of the wood, one behind it.
        .squad(
            "soldier",
            Side::Attacker,
            SquadOrder::MoveTo { to: at(40.0, 2.0) },
            &[at(17.0, 1.0), at(40.0, 2.0)],
        )
        // Hidden: behind the wood.
        .squad(
            "soldier",
            Side::Attacker,
            SquadOrder::Hold,
            &[at(44.0, 2.0)],
        )
        .build()
}

#[test]
fn a_side_sees_its_own_and_the_enemies_in_its_fog() {
    let w = fogged();
    let s = snapshot_for(&w, View::of(Side::Defender));
    assert_eq!(s.view(), View::of(Side::Defender));
    let agents: Vec<AgentRecord> = s.agents().collect();
    let positions: Vec<_> = agents.iter().map(|a| a.pos).collect();
    assert_eq!(positions, [at(3.0, 2.0), at(15.0, 2.0), at(17.0, 1.0)]);
    let squads: Vec<SquadRecord> = s.squads().collect();
    assert_eq!(squads.len(), 3);
    assert_eq!(squads[0].status, SquadStatus::Holding);
    // The half-seen enemy squad: one soldier, its own centroid, no orders.
    assert_eq!(squads[2].status, SquadStatus::Unknown);
    assert_eq!(squads[2].alive, 1);
    assert_eq!(squads[2].centroid, at(17.0, 1.0));
    assert_eq!(squads[2].target, at(17.0, 1.0));
    assert_eq!(
        s.fog().len(),
        w.vision.fog(Side::Defender).current.words().len()
    );

    // The attackers see the defender (it's in the open), and all of their own.
    let s = snapshot_for(&w, View::of(Side::Attacker));
    assert_eq!(s.agents().count(), 5);
}

#[test]
fn views_serialize_tagged_by_kind() {
    assert_eq!(
        serde_json::to_string(&View::of(Side::Attacker)).unwrap(),
        r#"{"kind":"side","side":"attacker"}"#
    );
    assert_eq!(
        serde_json::to_string(&View::All).unwrap(),
        r#"{"kind":"all"}"#
    );
}

#[test]
fn combat_events_serialize_to_tagged_json() {
    let shot = PresentationEvent::Shot {
        from: at(1.0, 2.0),
        to: at(3.0, 4.0),
        weapon: 3,
        side: Side::Defender,
        hit: true,
    };
    assert_eq!(
        serde_json::to_string(&shot).unwrap(),
        r#"{"kind":"shot","from":{"x":1.0,"y":2.0},"to":{"x":3.0,"y":4.0},"weapon":3,"side":"defender","hit":true}"#
    );
    let killed = PresentationEvent::Killed {
        at: at(1.0, 2.0),
        heading: 0.5,
        unit: 5,
        side: Side::Attacker,
        by: crate::core::events::Cause::Blast {
            from: crate::core::events::Blast::Ability {
                ability: 2,
                side: Side::Defender,
            },
        },
    };
    assert_eq!(
        serde_json::to_string(&killed).unwrap(),
        r#"{"kind":"killed","at":{"x":1.0,"y":2.0},"heading":0.5,"unit":5,"side":"attacker","by":{"kind":"blast","from":{"kind":"ability","ability":2,"side":"defender"}}}"#
    );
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
        audience: vec![Audience::EVERYONE; 2],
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
    assert_eq!(
        collect(&mut w.events, &w.vision, &w.map, &w.mission)
            .events
            .len(),
        1
    );
    assert!(w.events.out.is_empty() && w.events.demolish.is_empty());
}

#[test]
fn derived_stores_are_not_hashed() {
    let mut w = world();
    let before = state_hash(&w);
    w.spatial.rebuild(std::iter::empty());
    w.flow_fields = crate::movement::FlowFields::new(&w.content, &w.map);
    assert_eq!(before, state_hash(&w));
    w.rosters = crate::forces::Rosters::default();
    assert_eq!(before, state_hash(&w));
    let first = w.forces.squads.iter().next().map(|(id, _)| id).unwrap();
    w.forces.squads.get_mut(first).unwrap().order = SquadOrder::Hold;
    assert_ne!(before, state_hash(&w));
    let changed = state_hash(&w);
    let (_, a) = w.forces.agents.iter_mut().next().unwrap();
    a.suppression = 0.5;
    assert_ne!(changed, state_hash(&w));
}

#[test]
fn agents_carry_their_visual_state_and_squads_their_morale() {
    use crate::behavior::SquadState;
    let mut w = fogged();
    let ids: Vec<_> = w.forces.agents.iter().map(|(id, _)| id).collect();
    // The defender pinned; the first attacker squad routed; one attacker suppressed.
    w.forces.agents.get_mut(ids[0]).unwrap().suppression = 0.8;
    w.forces.agents.get_mut(ids[2]).unwrap().suppression = 0.4;
    let squads: Vec<_> = w.forces.squads.iter().map(|(id, _)| id).collect();
    let s = w.forces.squads.get_mut(squads[1]).unwrap();
    s.state = SquadState::Routed {
        since: Tick(0),
        to: crate::territory::Rally::Home,
    };
    s.morale = 0.1;
    w.forces.squads.get_mut(squads[0]).unwrap().morale = 0.5;

    let all = snapshot_for(&w, View::All);
    let agents: Vec<AgentRecord> = all.agents().collect();
    assert_eq!(agents[0].visual, Visual::Pinned);
    assert_eq!(agents[1].visual, Visual::Routing);
    assert_eq!(agents[2].visual, Visual::Suppressed);
    assert_eq!(agents[3].visual, Visual::Steady);
    assert!(agents.iter().all(|a| !a.seated));

    let defenders = snapshot_for(&w, View::of(Side::Defender));
    let records: Vec<SquadRecord> = defenders.squads().collect();
    // Own: morale × 255. Enemy: routed is visible, morale isn't, an advance isn't.
    assert_eq!(records[0].morale, 128);
    assert_eq!(records[0].status, SquadStatus::Pinned);
    assert_eq!(records[1].status, SquadStatus::Routed);
    assert_eq!(records[1].morale, 0);
    assert_eq!(records[2].status, SquadStatus::Unknown);
}

#[test]
fn an_enemy_garrison_shows_only_as_far_as_it_is_seen() {
    use crate::behavior::Stance;
    use crate::core::ids::DestructibleId;
    // A house east of a defender; two attackers sit in it, one on its west wall, one on
    // its east wall. The defender sees the west wall only.
    let map = TestMap::open(40, 10).building("House", rect(20, 2, 6, 6), 8);
    let house = DestructibleId(0);
    let mut w = TestWorld::new()
        .map(map)
        .squad(
            "soldier",
            Side::Defender,
            SquadOrder::Hold,
            &[at(20.0, 10.0)],
        )
        .squad(
            "soldier",
            Side::Attacker,
            SquadOrder::Garrison { building: house },
            &[at(41.0, 9.0), at(51.0, 9.0)],
        )
        .build();
    let ids: Vec<_> = w.forces.agents.iter().map(|(id, _)| id).collect();
    let seats = w.map.seats(house).to_vec();
    let west = seats.iter().position(|c| c.x == 20 && c.y == 5).unwrap();
    let east = seats.iter().position(|c| c.x == 25).unwrap();
    let sit = |w: &mut World, agent, seat: usize| {
        let at = w.map.cell_center(seats[seat]);
        let a = w.forces.agents.get_mut(agent).unwrap();
        a.pos = at;
        a.prev_pos = at;
        w.behavior.stances.insert_for_test(
            agent,
            Stance::Seated {
                building: house,
                seat: u8::try_from(seat).unwrap(),
            },
        );
        crate::testing::refresh(w);
    };
    sit(&mut w, ids[1], west);
    sit(&mut w, ids[2], east);
    let record = |w: &World, view| snapshot_for(w, view).destructibles().next().unwrap();
    assert_eq!(
        record(&w, View::All),
        DestructibleRecord {
            destroyed: false,
            wiring: 0,
            holder: Some(Side::Attacker),
            seated: 2
        }
    );
    assert_eq!(record(&w, View::of(Side::Attacker)).seated, 2);
    let seen = record(&w, View::of(Side::Defender));
    assert_eq!((seen.holder, seen.seated), (Some(Side::Attacker), 1));
    let seated: Vec<bool> = snapshot_for(&w, View::All)
        .agents()
        .map(|a| a.seated)
        .collect();
    assert_eq!(seated, [false, true, true]);
    // Nobody visible inside: the house shows no holder.
    let other = seats
        .iter()
        .position(|c| c.x == 25 && c.y != seats[east].y)
        .unwrap();
    sit(&mut w, ids[1], other);
    let seen = record(&w, View::of(Side::Defender));
    assert_eq!((seen.holder, seen.seated), (None, 0));
}

#[test]
fn territory_is_the_same_in_every_view_and_forward_waits_for_establish() {
    use crate::core::ids::SectorId;
    use crate::territory::Control;
    let row = format!("{}{}", "A".repeat(15), "B".repeat(15));
    let map = TestMap::open(30, 10).sectors(&[row.as_str(); 10]);
    let mut w = TestWorld::new()
        .map(map)
        .attacker_holds(&['B'])
        .squad("soldier", Side::Defender, SquadOrder::Hold, &[at(5.0, 5.0)])
        .build();
    let taken = Control {
        holder: Side::Attacker,
        since: Tick(0),
        capture: 0.0,
    };
    w.territory.set(SectorId(0), taken, 0.5);
    let words =
        |w: &World, view: View| -> Vec<SectorRecord> { snapshot_for(w, view).sectors().collect() };
    let defender = words(&w, View::of(Side::Defender));
    assert_eq!(defender, words(&w, View::of(Side::Attacker)));
    assert_eq!(defender, words(&w, View::All));
    assert_eq!(defender[0].holder, Side::Attacker);
    // A defender still stands in it: not forward.
    assert!(!defender[0].forward);
    assert_eq!(snapshot_for(&w, View::of(Side::Defender)).momentum(), 128);
    w.forces = crate::forces::Forces::default();
    w.territory.recount(&w.forces, &w.map);
    // Clear, but taken at tick 0 and the snapshot is at tick 7: not established yet.
    assert!(!words(&w, View::All)[0].forward);
    let establish = w.content.territory().establish;
    let mut later = w.clone();
    later.clock = Tick(0) + establish;
    let s = super::snapshot(&later, View::All);
    let sectors: Vec<SectorRecord> = s.sectors().collect();
    assert!(sectors[0].forward);
    assert!(sectors[0].supplied);
    assert!(
        !sectors[1].forward,
        "the attacker's own start is never forward"
    );
}
