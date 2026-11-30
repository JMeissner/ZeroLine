//! The view can't see what its side can't, and the picture remembers only what it saw.

use crate::ai::Picture;
use crate::core::clock::{Duration, Tick};
use crate::core::ids::SectorId;
use crate::core::math::Vec2;
use crate::forces::{Side, SquadOrder};
use crate::testing::{TestMap, TestWorld, at, commander_reads, place};
use crate::world::World;

const WEST: SectorId = SectorId(0);

/// 120 × 40 m: *Sector W* (x < 60 m) with a forest wall at x = 20–28 m, *Sector E* the
/// attacker's. The attacker looks west from x = 100 m: it sees up to the wall, not behind.
/// A defender squad of 3 stands in the open at x = 50 m (seen), another of 4 behind the wall
/// at x = 8 m (hidden).
fn world() -> World {
    let row = format!("{}{}{}", ".".repeat(10), "T".repeat(4), ".".repeat(46));
    let sectors = format!("{}{}", "W".repeat(30), "E".repeat(30));
    TestWorld::shipped()
        .map(TestMap::rows(&[row.as_str(); 20]).sectors(&[sectors.as_str(); 20]))
        .attacker_holds(&['E'])
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &[at(100.0, 18.0), at(100.0, 22.0)],
        )
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &[at(50.0, 16.0), at(50.0, 20.0), at(50.0, 24.0)],
        )
        .squad(
            "mg_team",
            Side::Defender,
            SquadOrder::Hold,
            &[at(8.0, 14.0), at(8.0, 18.0), at(8.0, 22.0), at(8.0, 26.0)],
        )
        .build()
}

#[test]
fn the_view_shows_the_enemy_in_sight_and_nothing_behind_the_wall() {
    let w = world();
    let reads = commander_reads(&w);
    let view = reads.view();
    assert_eq!(view.side(), Side::Attacker);
    let seen: Vec<Vec2> = view.enemies().map(|s| s.pos).collect();
    assert_eq!(seen, [at(50.0, 16.0), at(50.0, 20.0), at(50.0, 24.0)]);
    assert!(view.enemies().all(|s| s.pos.x > 28.0));
    // Its own squads only.
    let own: Vec<u32> = view.own_squads().map(|s| s.soldiers).collect();
    assert_eq!(own, [2]);
    // Territory as the snapshot shows it: holder, capture, contested, never a count.
    let west = view.sector(WEST);
    assert_eq!(west.holder, Side::Defender);
    assert!(!west.contested);
    assert!(west.supplied);
}

#[test]
fn enemy_structures_show_once_seen_and_a_minefield_never() {
    let mut w = world();
    place(&mut w, "sandbags", Side::Defender, 2, 2); // behind the wall
    place(&mut w, "minefield", Side::Defender, 36, 4); // in plain sight
    let reads = commander_reads(&w);
    assert_eq!(reads.view().enemy_structures().count(), 0);
    place(&mut w, "sandbags", Side::Defender, 20, 14); // in sight
    let reads = commander_reads(&w);
    let seen: Vec<_> = reads.view().enemy_structures().collect();
    assert_eq!(seen.len(), 1);
    assert_eq!((seen[0].x, seen[0].y), (20, 14));
}

#[test]
fn the_picture_holds_only_what_was_seen_and_forgets_it() {
    let mut w = world();
    let mut picture = Picture::new(2);
    let memory = Duration::from_seconds(60.0);
    picture.update(&commander_reads(&w).view());
    // Three seen in W; the four behind the wall never.
    assert_eq!(picture.remembered(WEST, w.clock, memory), 3);
    // They leave the attacker's sight: still remembered, for `memory`.
    let defenders: Vec<_> = w
        .forces
        .agents
        .iter()
        .filter(|(_, a)| (a.pos.x - 50.0).abs() < 1.0)
        .map(|(id, _)| id)
        .collect();
    for id in defenders {
        w.forces.agents.get_mut(id).unwrap().pos.x = 4.0;
    }
    crate::testing::refresh(&mut w);
    w.clock = Tick(memory.0);
    picture.update(&commander_reads(&w).view());
    assert_eq!(commander_reads(&w).view().enemies().count(), 0);
    assert_eq!(picture.remembered(WEST, w.clock, memory), 3);
    w.clock = Tick(memory.0 + 1);
    assert_eq!(picture.remembered(WEST, w.clock, memory), 0);
}
