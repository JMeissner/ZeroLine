//! Flow fields and the flow-field cache, on small `TestMap`s.

use super::*;
use crate::core::events::{Demolish, EventQueue};
use crate::core::grid::Cell;
use crate::core::ids::{DestructibleId, MovementClassId};
use crate::forces::{Side, SquadOrder};
use crate::map::{GroundKind, demolish};
use crate::movement::costs::StepCosts;
use crate::movement::flow_field::{FlowField, NO_ROUTE};
use crate::testing::{TestMap, TestWorld, at, rect, shipped_content, step};
use crate::world::World;

const FOOT: MovementClassId = MovementClassId(0);
const VEHICLE: MovementClassId = MovementClassId(1);

fn field(map: &Map, goal: Cell, class: MovementClassId) -> FlowField {
    let content = shipped_content();
    FlowField::build(
        &[goal],
        map.ground(),
        &StepCosts::new(content.class(class), map.cell_size()),
    )
}

/// The cells from `from` to the goal, following the field.
fn path(field: &FlowField, from: Cell) -> Vec<Cell> {
    let mut cells = vec![from];
    while let Some(next) = field.next(*cells.last().unwrap()) {
        cells.push(next);
        assert!(cells.len() < 10_000, "the field loops");
    }
    cells
}

fn kinds(map: &Map, cells: &[Cell]) -> Vec<GroundKind> {
    cells.iter().map(|&c| map.ground().get(c).kind()).collect()
}

fn load(map: TestMap) -> Map {
    Map::load(&map.build()).unwrap()
}

/// A 12 × 11 river crossing: water in columns 5–6, bridges at rows 1 and 9.
fn two_bridges() -> TestMap {
    TestMap::rows(&[".....~~....."; 11])
        .bridge("North", rect(4, 1, 4, 1))
        .bridge("South", rect(4, 9, 4, 1))
}

#[test]
fn the_field_routes_over_the_bridge() {
    let map = load(TestMap::rows(&[".....~~....."; 7]).bridge("B", rect(4, 3, 4, 1)));
    let f = field(&map, Cell { x: 1, y: 6 }, FOOT);
    let route = path(&f, Cell { x: 10, y: 0 });
    assert_eq!(*route.last().unwrap(), Cell { x: 1, y: 6 });
    assert!(kinds(&map, &route).contains(&GroundKind::Bridge));
    assert!(!kinds(&map, &route).contains(&GroundKind::Water));
}

#[test]
fn with_two_bridges_the_field_takes_the_cheaper_one() {
    let map = load(two_bridges());
    let f = field(&map, Cell { x: 1, y: 2 }, FOOT);
    let route = path(&f, Cell { x: 10, y: 2 });
    assert!(route.iter().any(|c| c.y == 1 && c.x == 5), "{route:?}");
    assert!(route.iter().all(|c| c.y < 5));
}

#[test]
fn foot_takes_the_ford_and_vehicles_go_round_by_the_bridge() {
    let rows = [".....~~....."; 11];
    let mut rows: Vec<String> = rows.iter().map(|r| (*r).to_owned()).collect();
    rows[5] = ".....ff.....".into();
    let refs: Vec<&str> = rows.iter().map(String::as_str).collect();
    let with_bridge = load(TestMap::rows(&refs).bridge("B", rect(4, 0, 4, 1)));
    let (from, goal) = (Cell { x: 10, y: 5 }, Cell { x: 1, y: 5 });

    let foot = path(&field(&with_bridge, goal, FOOT), from);
    assert!(kinds(&with_bridge, &foot).contains(&GroundKind::Ford));
    let vehicle = path(&field(&with_bridge, goal, VEHICLE), from);
    assert!(!kinds(&with_bridge, &vehicle).contains(&GroundKind::Ford));
    assert!(kinds(&with_bridge, &vehicle).contains(&GroundKind::Bridge));

    let no_bridge = load(TestMap::rows(&refs));
    let f = field(&no_bridge, goal, VEHICLE);
    assert_eq!(f.direction(from), NO_ROUTE);
    assert!(!f.has_route(from));
}

#[test]
fn no_corner_cutting_between_two_diagonal_water_cells() {
    let map = load(TestMap::rows(&[".~....", "~.....", "......"]).entry("E", at(9.0, 3.0)));
    let f = field(&map, Cell { x: 1, y: 1 }, FOOT);
    assert_eq!(f.direction(Cell { x: 0, y: 0 }), NO_ROUTE);
}

#[test]
fn roads_attract_vehicles_and_forest_repels_them() {
    let map = load(TestMap::rows(&[
        "============",
        "TTTTTTTTTTTT",
        "TTTTTTTTTTTT",
        "TTTTTTTTTTTT",
    ]));
    let (from, goal) = (Cell { x: 0, y: 3 }, Cell { x: 11, y: 3 });
    let vehicle = kinds(&map, &path(&field(&map, goal, VEHICLE), from));
    let roads = vehicle.iter().filter(|k| **k == GroundKind::Road).count();
    assert!(roads >= 4, "{vehicle:?}");
    // On foot the road isn't worth the detour.
    let foot = kinds(&map, &path(&field(&map, goal, FOOT), from));
    assert!(!foot.contains(&GroundKind::Road), "{foot:?}");
}

#[test]
fn the_same_inputs_give_the_same_field() {
    let map = load(two_bridges());
    let a = field(&map, Cell { x: 1, y: 2 }, FOOT);
    assert_eq!(a, field(&map, Cell { x: 1, y: 2 }, FOOT));
    assert_ne!(
        a.directions(),
        field(&map, Cell { x: 1, y: 3 }, FOOT).directions()
    );
}

#[test]
fn after_a_bridge_is_blown_the_field_takes_the_other_one() {
    let mut map = load(two_bridges());
    let mut requests = EventQueue::default();
    requests.push(Demolish {
        target: DestructibleId(0),
    });
    demolish(
        &mut map,
        &crate::testing::shipped_content(),
        &requests,
        &mut EventQueue::default(),
        &mut EventQueue::default(),
        &mut EventQueue::default(),
        &mut EventQueue::default(),
    );
    let route = path(
        &field(&map, Cell { x: 1, y: 2 }, FOOT),
        Cell { x: 10, y: 2 },
    );
    assert!(route.iter().any(|c| c.y == 9), "{route:?}");
}

fn ordered_world(map: TestMap) -> World {
    TestWorld::new()
        .map(map)
        .squad(
            "soldier",
            Side::Attacker,
            SquadOrder::MoveTo { to: at(3.0, 5.0) },
            &[at(21.0, 5.0)],
        )
        .squad(
            "jeep",
            Side::Attacker,
            SquadOrder::MoveTo { to: at(3.0, 5.0) },
            &[at(21.0, 9.0)],
        )
        .build()
}

fn update(w: &mut World, changes: &EventQueue<crate::core::events::MapChanged>) {
    flow_fields::update(
        &mut w.flow_fields,
        &w.map,
        &w.content,
        &w.forces.squads,
        &w.mission.home,
        &w.zones,
        changes,
    );
}

#[test]
fn the_cache_holds_the_fields_orders_need() {
    let mut w = ordered_world(two_bridges());
    assert_eq!(w.flow_fields.len(), 2);
    assert_eq!(w.flow_fields.builds(), 2);
    update(&mut w, &EventQueue::default());
    assert_eq!(w.flow_fields.builds(), 2, "nothing changed");

    let ids: Vec<_> = w.forces.squads.iter().map(|(id, _)| id).collect();
    w.forces.squads.get_mut(ids[0]).unwrap().order = SquadOrder::Hold;
    update(&mut w, &EventQueue::default());
    assert_eq!(w.flow_fields.len(), 1);
    assert_eq!(w.flow_fields.keys().next().unwrap().class, VEHICLE);
}

#[test]
fn a_map_change_rebuilds_only_the_classes_it_affects() {
    let map = two_bridges().building("House", rect(10, 5, 1, 1), 2);
    let mut w = ordered_world(map);
    let blow = |w: &mut World, target: u16| {
        w.events.demolish.push(Demolish {
            target: DestructibleId(target),
        });
        demolish(
            &mut w.map,
            &w.content,
            &w.events.demolish,
            &mut w.events.map_changed,
            &mut w.events.explosions,
            &mut w.events.collapses,
            &mut w.events.out,
        );
        let changes = std::mem::take(&mut w.events.map_changed);
        update(w, &changes);
        w.events.demolish.clear();
    };
    // A house turned to rubble changes only the vehicles' field: soldiers cross neither a
    // house nor its rubble, vehicles drive over the rubble.
    blow(&mut w, 2);
    assert_eq!(w.flow_fields.builds(), 3);
    // A blown bridge changes both.
    blow(&mut w, 0);
    assert_eq!(w.flow_fields.builds(), 5);
    assert_eq!(w.flow_fields.stale_count(), 0);
}

/// Five squads to four goals, three of them to the first, on `two_bridges`.
fn five_squads() -> World {
    let goals = [at(3.0, 5.0), at(3.0, 7.0), at(3.0, 9.0), at(3.0, 11.0)];
    let mut world = TestWorld::new().map(two_bridges());
    for (i, &to) in goals.iter().chain([goals[0], goals[0]].iter()).enumerate() {
        world = world.squad(
            "soldier",
            Side::Attacker,
            SquadOrder::MoveTo { to },
            &[at(21.0, 2.0 + f32::from(u8::try_from(i).unwrap()))],
        );
    }
    world.build()
}

fn blow_first_bridge(w: &mut World) {
    w.events.demolish.push(Demolish {
        target: DestructibleId(0),
    });
    demolish(
        &mut w.map,
        &w.content,
        &w.events.demolish,
        &mut w.events.map_changed,
        &mut w.events.explosions,
        &mut w.events.collapses,
        &mut w.events.out,
    );
    w.events.demolish.clear();
}

#[test]
fn stale_fields_are_rebuilt_within_the_tick_on_a_small_map() {
    let mut w = five_squads();
    assert_eq!((w.flow_fields.len(), w.flow_fields.builds()), (4, 4));
    step(
        &mut w,
        &[crate::orders::Command::new(
            crate::orders::Order::DebugDemolish {
                target: DestructibleId(0),
            },
        )],
    );
    assert_eq!(w.flow_fields.stale_count(), 0);
    assert_eq!(w.flow_fields.builds(), 8);
}

#[test]
fn with_little_work_a_tick_stale_fields_go_most_used_first_and_old_ones_serve_meanwhile() {
    let mut w = five_squads();
    let first = *w
        .flow_fields
        .keys()
        .find(|k| k.goal == Goal::Cell(Cell { x: 1, y: 2 }))
        .unwrap();
    let old = w.flow_fields.get(&first).unwrap().clone();
    blow_first_bridge(&mut w);
    let changes = std::mem::take(&mut w.events.map_changed);
    // A field on this map is 24 × 12 cells: a few hundred cells of work each.
    let tick = |w: &mut World, changes: &EventQueue<crate::core::events::MapChanged>| {
        flow_fields::update_within(
            &mut w.flow_fields,
            &w.map,
            &w.content,
            &w.forces.squads,
            &w.mission.home,
            &w.zones,
            changes,
            60,
        );
    };
    tick(&mut w, &changes);
    assert_eq!(
        w.flow_fields.stale_count(),
        4,
        "nothing finished in the first tick"
    );
    assert!(w.flow_fields.building());
    let none = EventQueue::default();
    let mut ticks = 1;
    while w.flow_fields.stale_count() == 4 {
        assert_eq!(
            *w.flow_fields.get(&first).unwrap(),
            old,
            "the old field serves meanwhile"
        );
        tick(&mut w, &none);
        ticks += 1;
    }
    assert!(ticks > 2, "a field takes several ticks of this little work");
    assert_eq!(w.flow_fields.stale_count(), 3);
    assert_ne!(
        *w.flow_fields.get(&first).unwrap(),
        old,
        "the most-used field goes first"
    );
    while w.flow_fields.stale_count() > 0 {
        tick(&mut w, &none);
    }
    assert!(!w.flow_fields.building());
    assert_eq!(w.flow_fields.builds(), 8);
}

#[test]
fn a_field_built_in_slices_is_the_field_built_at_once() {
    let map = load(two_bridges());
    let content = shipped_content();
    for (class, _) in content.classes() {
        let costs = StepCosts::new(content.class(class), map.cell_size());
        let goals = [Cell { x: 1, y: 2 }, Cell { x: 2, y: 9 }];
        let whole = FlowField::build(&goals, map.ground(), &costs);
        for slice in [1, 7, 50] {
            let mut build = crate::movement::flow_field::Build::start(&goals, map.ground(), &costs);
            while !build.done() {
                build.advance(slice);
            }
            assert_eq!(build.finish(), whole, "{slice} cells at a time");
        }
    }
}

#[test]
fn a_building_field_leads_to_the_nearest_door() {
    // A house in the middle of an open map, cells (8–11, 4–7).
    let map = load(TestMap::open(20, 12).building("House", rect(8, 4, 4, 4), 8));
    let content = shipped_content();
    let costs = StepCosts::new(content.class(FOOT), map.cell_size());
    let area = map.destructible(DestructibleId(0)).area;
    let doors = crate::map::seats::ring(area, 20, 12);
    let f = FlowField::build(&doors, map.ground(), &costs);
    let ground = map.ground();
    for i in 0..ground.len() {
        let cell = ground.cell_at(i);
        if !content.class(FOOT).passable(ground.get(cell).kind()) {
            continue;
        }
        let end = *path(&f, cell).last().unwrap();
        assert!(crate::map::seats::next_to(area, end), "{cell:?} → {end:?}");
    }
    // From due east of the house, the nearest door is on its east side, not round it.
    let end = *path(&f, Cell { x: 18, y: 5 }).last().unwrap();
    assert_eq!(end.x, 12, "{end:?}");
}

#[test]
fn a_garrison_order_builds_a_building_field_and_drops_it_when_the_house_falls() {
    let map = TestMap::open(20, 12).building("House", rect(8, 4, 4, 4), 8);
    let mut w = TestWorld::new()
        .map(map)
        .squad(
            "soldier",
            Side::Defender,
            SquadOrder::Garrison {
                building: DestructibleId(0),
            },
            &[at(3.0, 3.0)],
        )
        .build();
    assert!(
        w.flow_fields
            .keys()
            .any(|k| k.goal == Goal::Building(DestructibleId(0)))
    );
    w.events.demolish.push(Demolish {
        target: DestructibleId(0),
    });
    step(&mut w, &[]);
    assert_eq!(w.flow_fields.len(), 0);
}
