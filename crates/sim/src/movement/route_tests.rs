//! Routes over chunks, on small maps cut into small chunks: every cell that can reach the
//! goal does, never in a loop, and not much farther than the exact field's way.

use crate::content::Content;
use crate::core::grid::Cell;
use crate::core::ids::MovementClassId;
use crate::map::Map;
use crate::movement::chunks::Chunks;
use crate::movement::costs::StepCosts;
use crate::movement::crossings::Crossings;
use crate::movement::flow_field::{FlowField, GOAL};
use crate::movement::route::{Route, RouteView};
use crate::testing::{TestMap, rect, shipped_content};

const FOOT: MovementClassId = MovementClassId(0);
const VEHICLE: MovementClassId = MovementClassId(1);

struct Built {
    costs: StepCosts,
    route: Route,
    chunks: Chunks,
    exact: FlowField,
}

/// The route to `goals` over chunks of `size` cells, with every chunk's fine field built;
/// and the exact field.
fn built(map: &Map, goals: &[Cell], class: MovementClassId, size: u32, content: &Content) -> Built {
    let costs = StepCosts::new(content.class(class), map.cell_size());
    let ground = map.ground();
    let chunks = Chunks::sized(ground.width(), ground.height(), size, size);
    let crossings = Crossings::build(chunks, ground, &costs);
    let (mut route, _) = Route::new(goals.to_vec(), ground, &costs, &crossings);
    for chunk in chunks.ids() {
        let seeds = route.seeds(chunk, &crossings);
        route.set_fine(
            chunk,
            FlowField::build_in(chunks.rect(chunk), &seeds, ground, &costs),
        );
    }
    Built {
        exact: FlowField::build(goals, ground, &costs),
        costs,
        route,
        chunks,
    }
}

/// The cells from `from` to the goal along the route, or `None` if it has no way there.
fn walk(view: RouteView<'_>, from: Cell) -> Option<Vec<Cell>> {
    let mut cells = vec![from];
    loop {
        let here = *cells.last().unwrap();
        if view.direction(here) == GOAL {
            return Some(cells);
        }
        let next = view.next(here)?;
        assert!(
            !cells.contains(&next),
            "the route loops at {next:?}: {cells:?}"
        );
        cells.push(next);
    }
}

/// What walking `cells` costs: the step out of each but the last.
fn cost(map: &Map, costs: &StepCosts, cells: &[Cell]) -> u32 {
    cells
        .windows(2)
        .map(|w| {
            let diagonal = w[0].x != w[1].x && w[0].y != w[1].y;
            costs
                .step(map.ground().get(w[0]).kind(), diagonal)
                .expect("walks only on ground it can enter")
        })
        .sum()
}

/// Checks every passable cell: a way to the goal exactly where the exact field has one, no
/// loops, and at most `slack` times the exact cost, plus five open steps.
fn check(map: &Map, b: &Built, slack: f32) {
    let view = b.route.view(&b.chunks);
    let ground = map.ground();
    for i in 0..ground.len() {
        let cell = ground.cell_at(i);
        if !b.costs.passable(ground.get(cell).kind()) {
            continue;
        }
        let walked = walk(view, cell);
        assert_eq!(walked.is_some(), b.exact.has_route(cell), "{cell:?}");
        let (Some(cells), Some(exact)) = (walked, b.exact.cost(cell)) else {
            continue;
        };
        let got = cost(map, &b.costs, &cells);
        #[allow(clippy::cast_precision_loss)]
        let bound = exact as f32 * slack + 100.0;
        #[allow(clippy::cast_precision_loss)]
        let within = got as f32 <= bound;
        assert!(within, "{cell:?}: {got} against {exact}");
    }
}

#[test]
fn on_open_ground_the_route_is_nearly_straight() {
    let content = shipped_content();
    let map = Map::load(&TestMap::open(60, 44).build()).unwrap();
    for goal in [
        Cell { x: 3, y: 4 },
        Cell { x: 31, y: 20 },
        Cell { x: 59, y: 43 },
    ] {
        let b = built(&map, &[goal], FOOT, 8, &content);
        check(&map, &b, 1.04);
    }
}

/// Water across the middle with a gap at each end, and a pond in the west half: open ground
/// and dead ends in every chunk size.
fn river() -> TestMap {
    let mut rows: Vec<String> = Vec::new();
    for y in 0..40 {
        let row: String = (0..56)
            .map(|x| {
                let river = (26..=28).contains(&x) && (3..37).contains(&y);
                let pond = (6..14).contains(&x) && (10..30).contains(&y) && !(18..20).contains(&y);
                if river || pond { '~' } else { '.' }
            })
            .collect();
        rows.push(row);
    }
    let refs: Vec<&str> = rows.iter().map(String::as_str).collect();
    TestMap::rows(&refs).bridge("Mid", rect(25, 20, 5, 1))
}

#[test]
fn round_water_every_cell_that_can_reach_the_goal_does_without_looping() {
    let content = shipped_content();
    let map = Map::load(&river().build()).unwrap();
    for class in [FOOT, VEHICLE] {
        for size in [5, 8, 13] {
            for goal in [
                Cell { x: 2, y: 20 },
                Cell { x: 50, y: 5 },
                Cell { x: 10, y: 19 },
            ] {
                let b = built(&map, &[goal], class, size, &content);
                check(&map, &b, 1.2);
            }
        }
    }
}

#[test]
fn a_goal_of_many_cells_is_reached_at_its_nearest() {
    let content = shipped_content();
    let map = Map::load(&river().build()).unwrap();
    // A zone straddling four chunks.
    let goals: Vec<Cell> = (14..20)
        .flat_map(|y| (36..44).map(move |x| Cell { x, y }))
        .collect();
    let b = built(&map, &goals, FOOT, 8, &content);
    check(&map, &b, 1.2);
}

#[test]
fn a_one_chunk_route_is_the_exact_field() {
    let content = shipped_content();
    let map = Map::load(&river().build()).unwrap();
    let goal = Cell { x: 50, y: 5 };
    let ground = map.ground();
    let b = built(
        &map,
        &[goal],
        FOOT,
        ground.width().max(ground.height()),
        &content,
    );
    let view = b.route.view(&b.chunks);
    for i in 0..ground.len() {
        let cell = ground.cell_at(i);
        assert_eq!(view.direction(cell), b.exact.direction(cell), "{cell:?}");
    }
}

mod cache {
    use crate::behavior::SquadStatus;
    use crate::core::events::Demolish;
    use crate::core::ids::DestructibleId;
    use crate::core::math::Vec2;
    use crate::forces::{Side, SquadOrder};
    use crate::map::GroundKind;
    use crate::movement::FlowFields;
    use crate::movement::chunks::Chunks;
    use crate::testing::{TestMap, TestWorld, at, rect, refresh, step};
    use crate::world::World;

    /// A world on `map` cut into chunks of `size` cells, with one squad of soldiers at
    /// `from` ordered to `to`.
    fn world(map: TestMap, size: u32, from: Vec2, to: Vec2) -> World {
        let mut w = TestWorld::new()
            .map(map)
            .squad(
                "soldier",
                Side::Attacker,
                SquadOrder::MoveTo { to },
                &[from],
            )
            .build();
        let ground = w.map.ground();
        let chunks = Chunks::sized(ground.width(), ground.height(), size, size);
        w.flow_fields = FlowFields::with_chunks(&w.content, &w.map, chunks);
        refresh(&mut w);
        w
    }

    fn status(w: &World) -> SquadStatus {
        crate::testing::summaries(w).values().next().unwrap().status
    }

    #[test]
    fn a_squad_moves_the_tick_after_its_order_with_fields_only_where_it_goes() {
        let (from, to) = (at(8.0, 30.0), at(150.0, 50.0));
        let mut w = world(TestMap::open(80, 40), 8, from, to);
        // 10 × 5 chunks: fine fields where the squad stands, ahead, and at the goal.
        assert_eq!(w.flow_fields.chunks().count(), 50);
        assert!(
            w.flow_fields.fine_count() <= 6,
            "{}",
            w.flow_fields.fine_count()
        );
        // Its fields are ready for the first tick; out of contact, a soldier steers once
        // every `outOfContact.every` ticks.
        for _ in 0..w.content.behavior().out_of_contact_every {
            step(&mut w, &[]);
        }
        let a = w.forces.agents.iter().next().unwrap().1;
        assert!(a.pos.x > from.x, "moving: {:?}", a.pos);
        let mut most = 0;
        for _ in 0..2400 {
            step(&mut w, &[]);
            most = most.max(w.flow_fields.fine_count());
            if status(&w) == SquadStatus::Arrived {
                break;
            }
        }
        assert_eq!(status(&w), SquadStatus::Arrived);
        let a = w.forces.agents.iter().next().unwrap().1;
        assert!((a.pos - to).length() < 5.0, "{:?}", a.pos);
        assert!(most <= 8, "at most {most} fine fields at once");
    }

    /// Water down the middle (columns 40–42), bridges at rows 6 and 33.
    fn two_bridges() -> TestMap {
        let row = format!("{}{}{}", ".".repeat(40), "~".repeat(3), ".".repeat(40));
        TestMap::rows(&vec![row.as_str(); 40])
            .bridge("North", rect(39, 6, 5, 1))
            .bridge("South", rect(39, 33, 5, 1))
    }

    #[test]
    fn a_blown_bridge_sends_the_squad_round_by_the_other() {
        let (from, to) = (at(150.0, 16.0), at(10.0, 16.0));
        let mut w = world(two_bridges(), 8, from, to);
        for _ in 0..20 {
            step(&mut w, &[]);
        }
        w.events.demolish.push(Demolish {
            target: DestructibleId(0),
        });
        let mut south = false;
        for _ in 0..4000 {
            step(&mut w, &[]);
            for (_, a) in w.forces.agents.iter() {
                let cell = w.map.cell_at(a.pos).unwrap();
                assert_ne!(w.map.ground().get(cell).kind(), GroundKind::Water);
                south |= cell.y > 30;
            }
            if status(&w) == SquadStatus::Arrived {
                break;
            }
        }
        assert!(south, "crossed by the south bridge");
        assert_eq!(status(&w), SquadStatus::Arrived);
        assert_eq!(w.flow_fields.stale_count(), 0);
    }
}
