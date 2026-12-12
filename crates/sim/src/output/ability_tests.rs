//! Snapshot v12's ability sections, and the events each view gets (plan M9, Decisions 9, 11
//! and 13; plan M15, Decision 11).

use super::*;
use crate::core::clock::Tick;
use crate::core::math::vec2;
use crate::forces::{Side, SquadOrder};
use crate::orders::{Command, Order, Target};
use crate::output::INCOMING_TICKS;
use crate::testing::{TestMap, TestWorld, at, step};

/// 48 × 12 m in the assault: a defender at the west end, forest at x = 20–28 m. The
/// defender has the barrage (no gun) and the drone (a station in the south-west corner),
/// and 5 points, one every 10 s, up to 10; the attacker the barrage (a gun in the south-east
/// corner) and 6 points.
fn world() -> World {
    let map = TestMap::rows(&["..........TTTT.........."; 6]);
    TestWorld::new()
        .map(map)
        .structure("drone_station", Side::Defender, 0, 3)
        .structure("artillery_gun", Side::Attacker, 21, 3)
        .abilities(
            Side::Defender,
            &["recon_drone", "artillery_barrage"],
            (5, 10.0, 10),
        )
        .abilities(Side::Attacker, &["artillery_barrage"], (6, 10.0, 6))
        .squad("soldier", Side::Defender, SquadOrder::Hold, &[at(3.0, 2.0)])
        .build()
}

fn use_ability(w: &World, id: &str, target: Target) -> Command {
    Command::new(Order::UseAbility {
        ability: w.content.ability_id(id).unwrap(),
        target,
    })
}

/// The defender's drone over the east end and the attacker's barrage on the defender, cast
/// at tick 0; then `ticks` more ticks.
fn casts(ticks: u32) -> World {
    let mut w = world();
    let drone = use_ability(&w, "recon_drone", Target::Point { at: at(40.0, 2.0) });
    step(&mut w, &[drone]);
    let barrage = Command::new(Order::UseAbility {
        ability: w.content.ability_id("artillery_barrage").unwrap(),
        target: Target::Point { at: at(3.0, 2.0) },
    });
    // The attacker's cast goes through `orders` as the commander's would.
    crate::orders::apply(
        &[barrage],
        Side::Attacker,
        &crate::orders::Reads {
            content: &w.content,
            map: &w.map,
            mission: &w.mission,
            phase: w.phase,
            abilities: &w.abilities,
            momentum: 0.0,
            charges: &w.charges,
            clock: w.clock,
            rosters: &w.rosters,
            territory: &w.territory,
        },
        &mut crate::orders::Writes {
            squads: &mut w.forces.squads,
            zones: &mut w.zones,
            economy: &mut w.economy,
            events: &mut w.events,
        },
    );
    step(&mut w, &[]);
    for _ in 0..ticks {
        step(&mut w, &[]);
    }
    w
}

#[test]
#[rustfmt::skip]
#[allow(clippy::cast_possible_truncation)] // a handful of records
fn the_ability_sections_pack_the_documented_bytes() {
    let w = casts(0);
    assert_eq!(w.clock, Tick(2));
    let s = snapshot(&w, View::of(Side::Defender));
    let bytes = s.as_bytes();
    let l = SnapshotLayout::CURRENT;
    let word = |at: u32| u32::from_le_bytes(bytes[at as usize..at as usize + 4].try_into().unwrap());
    // 5 points (abilities cast from assets cost none), max 10, 2 ticks of 200 toward the
    // next (× 255 ≈ 3).
    assert_eq!(word(l.header.command), 5 | (10 << 8) | (3 << 16));
    assert_eq!(word(l.header.ability_count), 2);
    assert_eq!(word(l.header.strike_count), 2);
    assert_eq!(word(l.header.effect_count), 0);
    let start = (l.header.bytes
        + s.agents().count() as u32 * l.agent.stride
        + s.squads().count() as u32 * l.squad.stride
        + s.structures().count() as u32 * l.structure.stride
        + l.sector.stride) as usize;
    let w32 = |v: u32| v.to_le_bytes().to_vec();
    let f32 = |v: f32| v.to_le_bytes().to_vec();
    let expected: Vec<u8> = [
        // the drone (def 1): its one station reloading, 30 s less the 2 ticks since, 0 of 1
        // ready, unlimited flights
        w32(1), w32(600 - 2), w32(1 | (1 << 16)), w32(u32::MAX),
        // the barrage (def 0): no gun
        w32(0), w32(0), w32(3), w32(0),
        // the drone: defender, def 1, from its station; at (40, 2); 80 − 2 ticks to its
        // reveal, which is its end; the station's middle
        w32((1 << 8) | (1 << 24)), f32(40.0), f32(2.0), f32(40.0), f32(2.0), w32(78), w32(78),
        f32(3.0), f32(9.0),
        // the barrage: attacker, def 0, from its gun; at (3, 2); cast at tick 1: 160 − 1 to
        // its first shell; the gun's middle
        w32(1 | (1 << 24)), f32(3.0), f32(2.0), f32(3.0), f32(2.0), w32(159), w32(159 + 120),
        f32(45.0), f32(9.0),
    ]
    .concat();
    assert_eq!(&bytes[start..start + expected.len()], &expected[..]);
    // Nothing lands within 1.5 s yet.
    assert_eq!(word(l.header.incoming_count), 0);
    // The defender's drone in the air (plan M18): one aircraft record.
    assert_eq!(word(l.header.aircraft_count), 1);
    let air = start + expected.len();
    assert_eq!(word(air as u32 + l.aircraft.info) & 0xff, Side::Defender as u32);
    assert_eq!(word(air as u32 + l.aircraft.info) >> 24, 255, "unhurt");
    assert_eq!(word(air as u32 + l.aircraft.fall), 0, "flying");
    // The defender's own station, for the drone (plan M20): one asset record, its index in
    // the structure section, the drone's def, its reload, unlimited flights.
    assert_eq!(word(l.header.asset_count), 1);
    let asset = (air + l.aircraft.stride as usize) as u32;
    let station = s
        .structures()
        .position(|r| r.side == Some(Side::Defender))
        .unwrap();
    assert_eq!(word(asset + l.asset.structure), station as u32);
    assert_eq!(word(asset + l.asset.def), 1);
    assert_eq!(word(asset + l.asset.ready), 600 - 2);
    assert_eq!(word(asset + l.asset.ammo), u32::MAX);
    assert_eq!(asset as usize + l.asset.stride as usize + s.fog().len() * 4, bytes.len());
}

#[test]
fn the_incoming_impacts_are_where_and_when_the_shells_land() {
    let mut w = casts(0);
    // (tick it lands, where), from every snapshot's `incoming`.
    let mut told: Vec<(u32, crate::core::math::Vec2)> = Vec::new();
    let mut landed = Vec::new();
    for _ in 0..400 {
        for view in [
            View::All,
            View::of(Side::Defender),
            View::of(Side::Attacker),
        ] {
            let s = snapshot(&w, view);
            let strikes: Vec<_> = s.strikes().collect();
            for i in s.incoming() {
                assert!((1..=INCOMING_TICKS).contains(&i.ticks), "{i:?}");
                assert_eq!(strikes[i.strike as usize].side, Side::Attacker);
                let when = w.clock.0 + i.ticks;
                if !told.contains(&(when, i.at)) {
                    told.push((when, i.at));
                }
            }
        }
        let out = step(&mut w, &[]);
        for e in &out.events {
            if let PresentationEvent::Explosion { at, .. } = e {
                landed.push((w.clock.0, *at));
            }
        }
    }
    assert!(landed.len() >= 3, "{landed:?}");
    // Every shell was told about before it landed, at its tick and spot; and only those.
    // (The clock is the tick just stepped; it lands in that step.)
    let landed: Vec<_> = landed.into_iter().map(|(t, at)| (t - 1, at)).collect();
    assert_eq!(told, landed);
}

#[test]
fn a_strike_is_in_both_views_and_an_effect_only_in_its_sides() {
    let w = casts(80);
    for side in Side::BOTH {
        let s = snapshot(&w, View::of(side));
        let strikes: Vec<StrikeRecord> = s.strikes().collect();
        assert_eq!(strikes.len(), 1, "the drone is done; the barrage is coming");
        assert_eq!(strikes[0].side, Side::Attacker);
        assert_eq!(strikes[0].from, vec2(3.0, 2.0));
    }
    let own: Vec<EffectRecord> = snapshot(&w, View::of(Side::Defender)).effects().collect();
    assert_eq!(own.len(), 1);
    assert_eq!((own[0].kind, own[0].side), (1, Side::Defender));
    assert_eq!((own[0].at, own[0].radius), (vec2(40.0, 2.0), 100.0));
    assert_eq!(snapshot(&w, View::of(Side::Attacker)).effects().count(), 0);
    assert_eq!(snapshot(&w, View::All).effects().count(), 1);
}

#[test]
fn the_abilities_follow_the_missions_order_and_count_down() {
    let mut w = casts(0);
    let ready = |w: &World| -> Vec<(u16, u32)> {
        snapshot(w, View::of(Side::Defender))
            .abilities()
            .map(|a| (a.def, a.ready))
            .collect()
    };
    assert_eq!(ready(&w), [(1, 598), (0, 0)]);
    for _ in 0..598 {
        step(&mut w, &[]);
    }
    assert_eq!(ready(&w), [(1, 0), (0, 0)]);
    let attacker: Vec<u16> = snapshot(&w, View::of(Side::Attacker))
        .abilities()
        .map(|a| a.def)
        .collect();
    assert_eq!(attacker, [0]);
}

#[test]
fn all_has_no_points_and_no_abilities() {
    let w = casts(0);
    let s = snapshot(&w, View::All);
    assert_eq!(
        s.command(),
        CommandRecord {
            points: 0,
            max: 0,
            progress: 0
        }
    );
    assert_eq!(s.abilities().count(), 0);
    assert_eq!(s.strikes().count(), 2);
    let attacker = snapshot(&w, View::of(Side::Attacker)).command();
    assert_eq!((attacker.points, attacker.max), (6, 6));
}

/// One tick's output after `events` were pushed, stamped with `w`'s fog.
fn output(w: &mut World, events: &[PresentationEvent]) -> TickOutput {
    for e in events {
        w.events.out.push(e.clone());
    }
    collect(&mut w.events, &w.vision, &w.map, &w.mission)
}

#[test]
fn a_death_in_the_fog_goes_only_to_its_side() {
    let mut w = world();
    let hidden = PresentationEvent::Killed {
        at: at(40.0, 2.0),
        heading: 0.0,
        unit: 0,
        side: Side::Attacker,
        by: crate::core::events::Cause::Weapon { weapon: 0 },
    };
    let seen = PresentationEvent::Killed {
        at: at(10.0, 2.0),
        heading: 0.0,
        unit: 0,
        side: Side::Attacker,
        by: crate::core::events::Cause::Weapon { weapon: 0 },
    };
    let called = PresentationEvent::StrikeCalled {
        side: Side::Attacker,
        ability: 0,
        at: at(3.0, 2.0),
    };
    let rejected = PresentationEvent::CommandRejected {
        reason: "no".into(),
        command: Command::new(Order::StartAssault),
    };
    let out = output(
        &mut w,
        &[
            hidden.clone(),
            seen.clone(),
            called.clone(),
            rejected.clone(),
        ],
    );
    assert_eq!(
        out.events_for(View::of(Side::Defender)).events,
        [seen.clone(), called.clone(), rejected.clone()]
    );
    assert_eq!(
        out.events_for(View::of(Side::Attacker)).events,
        [hidden.clone(), seen.clone(), called.clone()]
    );
    assert_eq!(
        out.events_for(View::All).events,
        [hidden, seen, called, rejected]
    );
}

#[test]
fn squad_events_go_to_their_side() {
    let mut w = world();
    let squad = crate::forces::SquadRef {
        index: 1,
        version: 1,
    };
    let rallied = PresentationEvent::SquadRallied {
        squad,
        side: Side::Attacker,
    };
    let destroyed = PresentationEvent::SquadDestroyed {
        squad,
        side: Side::Defender,
        unit: 0,
        at: at(1.0, 1.0),
    };
    let out = output(&mut w, &[rallied.clone(), destroyed.clone()]);
    assert_eq!(out.events_for(View::of(Side::Defender)).events, [destroyed]);
    assert_eq!(out.events_for(View::of(Side::Attacker)).events, [rallied]);
}
