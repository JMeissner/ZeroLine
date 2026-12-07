use super::*;
use crate::core::events::Demolish;
use crate::core::grid::{Cell, CellRect};
use crate::core::ids::{DestructibleId, StructureDefId, StructureId};
use crate::forces::Side;
use crate::map::{Ground, GroundKind, Terrain};
use crate::testing::{TestMap, rect, shipped_content};

fn map() -> Map {
    let def = TestMap::rows(&["......~~......"; 6])
        .bridge("Bridge", rect(5, 2, 4, 1))
        .build();
    Map::load(&def).unwrap()
}

fn area(x: u32, y: u32, w: u32, h: u32) -> CellRect {
    CellRect {
        min: Cell { x, y },
        max: Cell {
            x: x + w - 1,
            y: y + h - 1,
        },
    }
}

fn def(id: &str) -> StructureDefId {
    shipped_content().structure_id(id).unwrap()
}

/// Runs `build` with these requests; returns the map changes.
fn run(map: &mut Map, builds: &[Build], clears: &[Clear], spent: &[MineSpent]) -> Vec<MapChanged> {
    fn queue<T: Copy>(items: &[T]) -> EventQueue<T> {
        let mut q = EventQueue::default();
        for &i in items {
            q.push(i);
        }
        q
    }
    let mut changes = EventQueue::default();
    build(
        map,
        &shipped_content(),
        &queue(builds),
        &queue(clears),
        &EventQueue::default(),
        &queue(spent),
        &mut changes,
    );
    changes.drain().collect()
}

fn place(map: &mut Map, id: &str, at: CellRect) -> (StructureId, Vec<MapChanged>) {
    let changes = run(
        map,
        &[Build {
            def: def(id),
            side: Side::Defender,
            footprint: crate::testing::footprint(&shipped_content(), def(id), at),
            start: crate::core::events::StructureStart::Placed,
        }],
        &[],
        &[],
    );
    let (sid, _) = map.structures().iter().last().unwrap();
    (sid, changes)
}

#[test]
fn sandbags_change_the_ground_and_removing_them_gives_it_back() {
    let mut map = map();
    let at = area(1, 1, 4, 1);
    let (id, changes) = place(&mut map, "sandbags", at);
    assert_eq!(changes, [MapChanged { area: at }]);
    assert_eq!(
        *map.ground().get(Cell { x: 2, y: 1 }),
        Ground::Structure {
            id,
            kind: GroundKind::Sandbags
        }
    );
    assert_eq!(
        map.ground_kind_at(crate::core::math::vec2(3.0, 3.0)),
        Some(GroundKind::Sandbags)
    );
    let changes = run(&mut map, &[], &[Clear { structure: id }], &[]);
    assert_eq!(changes, [MapChanged { area: at }]);
    assert_eq!(
        *map.ground().get(Cell { x: 2, y: 1 }),
        Ground::Terrain(Terrain::Open)
    );
    assert!(map.structures().is_empty());
}

#[test]
fn a_minefield_leaves_the_ground_alone_and_runs_out_of_mines() {
    let mut map = map();
    let (id, changes) = place(&mut map, "minefield", area(0, 0, 4, 4));
    assert_eq!(changes, []);
    assert_eq!(
        *map.ground().get(Cell { x: 1, y: 1 }),
        Ground::Terrain(Terrain::Open)
    );
    let full = shipped_content()
        .structure(def("minefield"))
        .mines()
        .unwrap()
        .charges;
    assert_eq!(map.structure(id).unwrap().charges(), full);
    run(&mut map, &[], &[], &[MineSpent { structure: id }]);
    assert_eq!(map.structure(id).unwrap().charges(), full - 1);
    for _ in 1..full {
        run(&mut map, &[], &[], &[MineSpent { structure: id }]);
    }
    assert!(map.structure(id).is_none());
}

#[test]
fn a_roadblock_on_a_bridge_falls_with_it() {
    let mut map = map();
    let at = area(5, 2, 4, 1);
    let (id, _) = place(&mut map, "roadblock", at);
    assert_eq!(
        map.ground().get(Cell { x: 6, y: 2 }).kind(),
        GroundKind::Roadblock
    );
    let mut requests = EventQueue::default();
    requests.push(Demolish {
        target: DestructibleId(0),
    });
    let mut changes = EventQueue::default();
    crate::map::demolish(
        &mut map,
        &shipped_content(),
        &requests,
        &mut changes,
        &mut EventQueue::default(),
        &mut EventQueue::default(),
        &mut EventQueue::default(),
    );
    assert!(map.structure(id).is_none());
    assert_eq!(
        map.ground().get(Cell { x: 6, y: 2 }).kind(),
        GroundKind::Water
    );
    assert_eq!(
        map.ground().get(Cell { x: 5, y: 2 }).kind(),
        GroundKind::Open
    );
    assert!(changes.iter().any(|c| c.area == at));
}
