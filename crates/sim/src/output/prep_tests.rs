//! Snapshot v5's prep sections: phase, budget, zones and structures, and who sees what.

use crate::core::events::{Build, EventQueue};
use crate::core::grid::{Cell, CellRect};
use crate::forces::{Side, SquadOrder};
use crate::map::CellArea;
use crate::mission::Phase;
use crate::output::{SnapshotLayout, View};
use crate::testing::{TestMap, TestWorld, at, rect, refresh};
use crate::world::World;
use crate::zones::{Zone, ZoneRef};

fn place(w: &mut World, id: &str, side: Side, x: u32, y: u32) {
    let def = w.content.structure_id(id).unwrap();
    let (width, height) = w.content.structure(def).size(false);
    let mut builds = EventQueue::default();
    builds.push(Build {
        def,
        side,
        area: CellRect {
            min: Cell { x, y },
            max: Cell {
                x: x + width - 1,
                y: y + height - 1,
            },
        },
    });
    crate::map::build(
        &mut w.map,
        &w.content,
        &builds,
        &EventQueue::default(),
        &EventQueue::default(),
        &mut EventQueue::default(),
    );
}

/// In prep with 500 left: a defender zone held by one squad, an attacker zone; defender
/// sandbags and a minefield in the west, attacker sandbags far east behind a forest wall.
fn world() -> World {
    let mut rows = vec![".".repeat(60); 20];
    for row in &mut rows {
        row.replace_range(30..34, "TTTT");
    }
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let mut w = TestWorld::shipped()
        .map(TestMap::rows(&rows))
        .prep(500, rect(0, 0, 30, 20))
        .build();
    let own = w.zones.insert(Zone {
        side: Side::Defender,
        area: rect(2, 3, 10, 2),
    });
    w.zones.insert(Zone {
        side: Side::Attacker,
        area: rect(50, 3, 5, 2),
    });
    let rifles = w.content.unit_id("rifle_squad").unwrap();
    let squad = w.forces.squads.spawn(crate::forces::Squad::new(
        rifles,
        Side::Defender,
        SquadOrder::HoldZone {
            zone: ZoneRef::of(own),
        },
    ));
    w.forces
        .agents
        .spawn(crate::forces::Agent::new(squad, at(10.0, 8.0), 0.0, 100.0));
    place(&mut w, "sandbags", Side::Defender, 4, 8);
    place(&mut w, "minefield", Side::Defender, 10, 10);
    place(&mut w, "sandbags", Side::Attacker, 50, 10);
    w.economy = crate::economy::Economy::new(500);
    refresh(&mut w);
    w
}

#[test]
#[rustfmt::skip]
#[allow(clippy::decimal_bitwise_operands)] // cell coordinates, packed as the docs say
fn packs_the_documented_prep_bytes() {
    let w = world();
    let bytes = crate::output::snapshot(&w, View::of(Side::Defender)).into_bytes();
    let l = SnapshotLayout::CURRENT;
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    assert_eq!(word(l.header.phase as usize), 0);
    assert_eq!(word(l.header.budget as usize), 500);
    assert_eq!(word(l.header.zone_count as usize), 1);
    // Own sandbags and minefield; the enemy's sandbags are behind the forest.
    assert_eq!(word(l.header.structure_count as usize), 2);
    let fog_words = word(l.header.fog_words as usize) as usize;
    let zones = l.header.bytes as usize + l.agent.stride as usize + l.squad.stride as usize;
    let zone: Vec<u32> = (0..5).map(|i| word(zones + 4 * i)).collect();
    // ref (1, 1); origin (2, 3); 10 × 2 cells; one squad holds it
    assert_eq!(zone, [1, 1, 2 | (3 << 16), 10 | (2 << 16), 1]);
    let structures = zones + l.zone.stride as usize;
    let sandbags: Vec<u32> = (0..6).map(|i| word(structures + 4 * i)).collect();
    // ref (1, 1); def 0, defender; origin (4, 8); 4 × 1 cells; no mines
    assert_eq!(sandbags, [1, 1, 0, 4 | (8 << 16), 4 | (1 << 16), 0]);
    let field: Vec<u32> = (0..6).map(|i| word(structures + l.structure.stride as usize + 4 * i)).collect();
    assert_eq!(field, [2, 1, 2, 10 | (10 << 16), 8 | (8 << 16), 8]);
    assert_eq!(
        bytes.len(),
        structures
            + 2 * l.structure.stride as usize
            + l.sector.stride as usize
            + fog_words * l.fog.stride as usize
    );
}

#[test]
fn the_reader_agrees_and_each_side_sees_its_own() {
    let w = world();
    let mine = crate::output::snapshot(&w, View::of(Side::Defender));
    assert_eq!(mine.phase(), Phase::Prep);
    assert_eq!(mine.budget(), 500);
    let zones: Vec<_> = mine.zones().collect();
    assert_eq!(zones.len(), 1);
    assert_eq!(
        zones[0].area,
        CellArea {
            x: 2,
            y: 3,
            width: 10,
            height: 2
        }
    );
    assert_eq!(zones[0].squads, 1);
    let structures: Vec<_> = mine.structures().collect();
    assert_eq!(structures[1].charges, 8);
    assert_eq!(structures[1].side, Some(Side::Defender));

    // The attacker: its own zone and sandbags, no budget, and never the minefield.
    let theirs = crate::output::snapshot(&w, View::of(Side::Attacker));
    assert_eq!(theirs.budget(), 0);
    assert_eq!(theirs.zones().count(), 1);
    assert!(theirs.structures().all(|s| s.side == Some(Side::Attacker)));

    // Everything for `View::All`, but no budget.
    let all = crate::output::snapshot(&w, View::All);
    assert_eq!(all.budget(), 0);
    assert_eq!(all.zones().count(), 2);
    assert_eq!(all.structures().count(), 3);
}

#[test]
fn enemy_sandbags_appear_once_seen_and_a_minefield_never() {
    let mut w = world();
    // An attacker squad looking at the defender's works from close by.
    let rifles = w.content.unit_id("rifle_squad").unwrap();
    let squad = w.forces.squads.spawn(crate::forces::Squad::new(
        rifles,
        Side::Attacker,
        SquadOrder::Hold,
    ));
    w.forces
        .agents
        .spawn(crate::forces::Agent::new(squad, at(20.0, 30.0), 0.0, 100.0));
    refresh(&mut w);
    let theirs = crate::output::snapshot(&w, View::of(Side::Attacker));
    let seen: Vec<_> = theirs
        .structures()
        .filter(|s| s.side == Some(Side::Defender))
        .collect();
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert_eq!(seen[0].def, 0);
    assert_eq!(seen[0].charges, 0);
}
