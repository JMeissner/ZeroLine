use super::*;
use crate::core::grid::Cell;
use crate::core::ids::DestructibleId;
use crate::map::{Ground, Terrain};
use crate::testing::{TestMap, rect, shipped_content};

/// `B1` spans the river at row 1, `B2` at row 3; a house stands on the east bank.
fn map() -> Map {
    let def = TestMap::rows(&["..~~..", "..~~..", "..~~..", "..~~..", "......"])
        .bridge("B1", rect(1, 1, 4, 1))
        .bridge("B2", rect(1, 3, 4, 1))
        .building("House", rect(5, 4, 1, 1), 2)
        .build();
    Map::load(&def).unwrap()
}

fn run(map: &mut Map, targets: &[u16]) -> (Vec<MapChanged>, Vec<PresentationEvent>) {
    let (changes, _, out) = run_all(map, targets);
    (changes, out)
}

fn run_all(
    map: &mut Map,
    targets: &[u16],
) -> (Vec<MapChanged>, Vec<Explosion>, Vec<PresentationEvent>) {
    let (changes, explosions, _, out) = run_with(map, targets, &[]);
    (changes, explosions, out)
}

/// `demolish` with these requests, after these blasts.
fn run_with(
    map: &mut Map,
    targets: &[u16],
    blasts: &[Explosion],
) -> (
    Vec<MapChanged>,
    Vec<Explosion>,
    Vec<Collapse>,
    Vec<PresentationEvent>,
) {
    let mut requests = EventQueue::default();
    for &t in targets {
        requests.push(Demolish {
            target: DestructibleId(t),
        });
    }
    let mut changes = EventQueue::default();
    let mut explosions = EventQueue::default();
    for &b in blasts {
        explosions.push(b);
    }
    let mut collapses = EventQueue::default();
    let mut out = EventQueue::default();
    demolish(
        map,
        &shipped_content(),
        &requests,
        &mut changes,
        &mut explosions,
        &mut collapses,
        &mut out,
    );
    (
        changes.drain().collect(),
        explosions.drain().skip(blasts.len()).collect(),
        collapses.drain().collect(),
        out.drain().collect(),
    )
}

#[test]
fn a_demolition_is_a_blast_over_its_area() {
    let mut map = map();
    let (_, explosions, _) = run_all(&mut map, &[0]);
    // B1 covers cells (1..=4, 1): (2, 2)–(10, 4) m, grown by the margin on every side.
    let blast = shipped_content().combat().demolition;
    assert_eq!(explosions.len(), 1);
    let e = explosions[0];
    let m = vec2(blast.margin, blast.margin);
    assert_eq!(
        e.area,
        BlastArea::Rect {
            min: vec2(2.0, 2.0) - m,
            max: vec2(10.0, 4.0) + m
        }
    );
    assert!((e.damage - blast.damage).abs() < 1e-6);
}

#[test]
fn a_blown_bridge_turns_to_water() {
    let mut map = map();
    let (changes, out) = run(&mut map, &[0]);
    assert_eq!(
        *map.ground().get(Cell { x: 2, y: 1 }),
        Ground::Terrain(Terrain::Water)
    );
    assert_eq!(
        *map.ground().get(Cell { x: 1, y: 1 }),
        Ground::Terrain(Terrain::Open)
    );
    assert_eq!(
        *map.ground().get(Cell { x: 2, y: 3 }),
        Ground::Bridge(DestructibleId(1))
    );
    assert_eq!(
        map.destructible(DestructibleId(0)).state,
        DestructibleState::Destroyed
    );
    assert_eq!(
        changes,
        [MapChanged {
            area: map.destructible(DestructibleId(0)).area
        }]
    );
    assert_eq!(
        out,
        [PresentationEvent::Demolished {
            target: DestructibleId(0)
        }]
    );
}

#[test]
fn a_blown_building_turns_to_rubble() {
    let mut map = map();
    run(&mut map, &[2]);
    assert_eq!(*map.ground().get(Cell { x: 5, y: 4 }), Ground::Rubble);
}

#[test]
fn requests_are_applied_in_order_and_only_once() {
    let mut map = map();
    let (changes, out) = run(&mut map, &[1, 0, 1]);
    assert_eq!(changes.len(), 2);
    assert_eq!(
        out,
        [
            PresentationEvent::Demolished {
                target: DestructibleId(1)
            },
            PresentationEvent::Demolished {
                target: DestructibleId(0)
            },
        ]
    );
    assert_eq!(
        *map.ground().get(Cell { x: 2, y: 3 }),
        Ground::Terrain(Terrain::Water)
    );
}

/// A blast of radius 2 m at (`x`, `y`) m that wears down by `structure_damage`.
fn shell(x: Scalar, y: Scalar, structure_damage: Scalar) -> Explosion {
    Explosion {
        area: BlastArea::Circle {
            at: vec2(x, y),
            radius: 2.0,
        },
        damage: 50.0,
        suppression: 0.5,
        structure_damage,
        from: Blast::Mine { structure: 0 },
    }
}

const HOUSE: DestructibleId = DestructibleId(2);

#[test]
fn blasts_wear_a_building_down_and_it_falls_at_zero() {
    let mut map = map();
    // The house covers (10, 8)–(12, 10) m (100 hp); a shell 1 m off its east wall.
    let (changes, _, collapses, out) = run_with(&mut map, &[], &[shell(13.0, 9.0, 60.0)]);
    assert_eq!(
        map.destructible(HOUSE).state,
        DestructibleState::Intact { hp: 40.0 }
    );
    assert!(changes.is_empty() && collapses.is_empty() && out.is_empty());
    // Two more in one tick, and a request for it: it falls once.
    let blasts = [shell(13.0, 9.0, 60.0), shell(11.0, 9.0, 60.0)];
    let (changes, explosions, collapses, out) = run_with(&mut map, &[2], &blasts);
    assert_eq!(map.destructible(HOUSE).state, DestructibleState::Destroyed);
    assert_eq!(*map.ground().get(Cell { x: 5, y: 4 }), Ground::Rubble);
    assert_eq!(
        changes,
        [MapChanged {
            area: map.destructible(HOUSE).area
        }]
    );
    assert_eq!(explosions.len(), 1, "one demolition blast");
    assert_eq!(
        collapses,
        [Collapse {
            min: vec2(10.0, 8.0),
            max: vec2(12.0, 10.0)
        }]
    );
    assert_eq!(out, [PresentationEvent::Demolished { target: HOUSE }]);
}

#[test]
fn bridges_and_buildings_out_of_reach_are_untouched() {
    let mut map = map();
    // One on B1, one 2.5 m east of the house.
    let blasts = [shell(5.0, 3.0, 500.0), shell(14.5, 9.0, 500.0)];
    let (changes, _, collapses, out) = run_with(&mut map, &[], &blasts);
    assert!(changes.is_empty() && collapses.is_empty() && out.is_empty());
    for d in map.destructibles() {
        assert_eq!(
            d.state,
            DestructibleState::Intact { hp: 100.0 },
            "{}",
            d.name
        );
    }
}

#[test]
fn a_blown_bridge_is_no_collapse() {
    let mut map = map();
    let (_, _, collapses, _) = run_with(&mut map, &[0], &[]);
    assert_eq!(collapses, []);
}

#[test]
fn blasts_wear_sandbags_down_and_take_them_away_but_not_mines() {
    use crate::core::events::Build;
    use crate::forces::Side;
    let content = shipped_content();
    let mut map = Map::load(&TestMap::open(20, 20).build()).unwrap();
    let mut builds = EventQueue::default();
    // Sandbags over (16, 12)–(24, 14) m; a minefield over (0, 0)–(16, 16) m.
    for (id, area) in [
        ("sandbags", rect(8, 6, 4, 1)),
        ("minefield", rect(0, 0, 8, 8)),
    ] {
        let def = content.structure_id(id).unwrap();
        builds.push(Build {
            def,
            side: Side::Defender,
            footprint: crate::testing::footprint(&content, def, crate::map::cell_rect(area)),
            start: crate::core::events::StructureStart::Placed,
        });
    }
    crate::map::build(
        &mut map,
        &content,
        &builds,
        &EventQueue::default(),
        &EventQueue::default(),
        &EventQueue::default(),
        &mut EventQueue::default(),
    );
    let ids: Vec<StructureId> = map.structures().iter().map(|(id, _)| id).collect();
    let mines = map.structure(ids[1]).unwrap().charges();
    let blasts = [shell(20.0, 15.5, 60.0), shell(8.0, 8.0, 60.0)];
    let (changes, _, _, _) = run_with(&mut map, &[], &blasts);
    assert_eq!(changes, []);
    assert_eq!(
        map.structure(ids[0]).unwrap().state,
        StructureState::Standing { hp: 40.0 }
    );
    let (changes, _, _, _) = run_with(&mut map, &[], &blasts);
    assert_eq!(map.structure(ids[0]), None);
    let area = crate::map::cell_rect(rect(8, 6, 4, 1));
    assert_eq!(changes, [MapChanged { area }]);
    assert_eq!(
        *map.ground().get(Cell { x: 9, y: 6 }),
        Ground::Terrain(Terrain::Open)
    );
    assert_eq!(map.structure(ids[1]).unwrap().charges(), mines);
}
