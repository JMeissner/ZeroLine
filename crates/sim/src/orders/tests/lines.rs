//! Lines of sandbags and roadblocks: as long as the player drags them, paid per cell,
//! standing as pieces of the default length; a minefield keeps its fixed size.

use super::{prep_world, reason, structure};
use crate::core::grid::{Cell, CellRect};
use crate::map::StructureRef;
use crate::orders::{Command, Order};
use crate::testing::step;
use crate::world::World;

fn line(w: &World, id: &str, x: u32, y: u32, turned: bool, length: Option<u32>) -> Order {
    Order::Build {
        structure: structure(w, id),
        at: Cell { x, y },
        turned,
        length,
    }
}

fn pieces(w: &World) -> Vec<CellRect> {
    w.map.structures().iter().map(|(_, s)| s.area).collect()
}

#[test]
fn a_line_is_paid_per_cell_and_stands_as_pieces() {
    let mut w = prep_world();
    // Sandbags: 5 per cell, pieces of 4.
    let order = line(&w, "sandbags", 10, 10, false, Some(10));
    step(&mut w, &[Command::new(order)]);
    assert_eq!(w.economy.budget(), 300 - 50);
    let rect = |x0, y0, x1, y1| CellRect {
        min: Cell { x: x0, y: y0 },
        max: Cell { x: x1, y: y1 },
    };
    assert_eq!(
        pieces(&w),
        [
            rect(10, 10, 13, 10),
            rect(14, 10, 17, 10),
            rect(18, 10, 19, 10)
        ]
    );
    // Selling every piece gives it all back.
    let sell: Vec<Command> = w
        .map
        .structures()
        .iter()
        .map(|(id, _)| {
            Command::new(Order::RemoveStructure {
                structure: StructureRef::of(id),
            })
        })
        .collect();
    step(&mut w, &sell);
    assert_eq!(w.economy.budget(), 300);
    assert!(w.map.structures().is_empty());
}

#[test]
fn a_turned_line_runs_down_and_a_short_rest_joins_the_piece_before_it() {
    let mut w = prep_world();
    // 9 cells: 4 + 5, as a rest of 1 is under the shortest line (2).
    let order = line(&w, "sandbags", 40, 2, true, Some(9));
    step(&mut w, &[Command::new(order)]);
    assert_eq!(w.economy.budget(), 300 - 45);
    let rect = |x0, y0, x1, y1| CellRect {
        min: Cell { x: x0, y: y0 },
        max: Cell { x: x1, y: y1 },
    };
    assert_eq!(pieces(&w), [rect(40, 2, 40, 5), rect(40, 6, 40, 10)]);
}

#[test]
fn without_a_length_a_line_is_its_default_and_costs_as_before() {
    let mut w = prep_world();
    let order = line(&w, "sandbags", 10, 10, false, None);
    step(&mut w, &[Command::new(order)]);
    let order = line(&w, "roadblock", 10, 14, false, None);
    step(&mut w, &[Command::new(order)]);
    assert_eq!(w.economy.budget(), 300 - 20 - 40);
    assert_eq!(pieces(&w).len(), 2);
}

#[test]
fn a_length_out_of_bounds_or_on_a_fixed_shape_is_refused() {
    let mut w = prep_world();
    let long = line(&w, "sandbags", 10, 10, false, Some(31));
    assert_eq!(reason(&mut w, long), "Sandbag position: 2 to 30 cells long");
    let short = line(&w, "sandbags", 10, 10, false, Some(1));
    assert_eq!(
        reason(&mut w, short),
        "Sandbag position: 2 to 30 cells long"
    );
    let mines = line(&w, "minefield", 10, 10, false, Some(8));
    assert_eq!(reason(&mut w, mines), "Minefield has a fixed size");
}

#[test]
fn a_line_too_dear_is_refused_whole() {
    let mut w = prep_world();
    w.economy = crate::economy::Economy::new(100, &w.mission);
    let dear = line(&w, "sandbags", 10, 1, false, Some(30));
    assert_eq!(
        reason(&mut w, dear),
        "Not enough budget: needs 150, 100 left"
    );
}
