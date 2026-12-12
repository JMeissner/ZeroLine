//! Lines of sandbags and roadblocks: drawn between two cells at any angle, paid per cell of
//! length, standing as pieces of the default length; a minefield keeps its fixed size.

use super::{prep_world, reason, structure};
use crate::core::grid::{Cell, CellRect};
use crate::core::line::line_cells;
use crate::forces::Side;
use crate::map::{Footprint, StructureRef};
use crate::orders::{Command, Layout, Order};
use crate::testing::step;
use crate::world::World;

fn c(x: u32, y: u32) -> Cell {
    Cell { x, y }
}

fn line(w: &World, id: &str, from: Cell, to: Cell) -> Order {
    Order::Build {
        structure: structure(w, id),
        layout: Layout::Line { from, to },
    }
}

fn rect(x0: u32, y0: u32, x1: u32, y1: u32) -> CellRect {
    CellRect {
        min: c(x0, y0),
        max: c(x1, y1),
    }
}

fn pieces(w: &World) -> Vec<CellRect> {
    w.map
        .structures()
        .iter()
        .map(|(_, s)| s.footprint.bounds())
        .collect()
}

fn sell_all(w: &mut World) {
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
    step(w, &sell);
}

#[test]
fn a_line_is_paid_per_cell_and_stands_as_pieces() {
    let mut w = prep_world();
    // Sandbags: 5 per cell, pieces of 4.
    let order = line(&w, "sandbags", c(10, 10), c(19, 10));
    step(&mut w, &[Command::new(order)]);
    assert_eq!(w.supplies.stock(Side::Defender), 300 - 50);
    assert_eq!(
        pieces(&w),
        [
            rect(10, 10, 13, 10),
            rect(14, 10, 17, 10),
            rect(18, 10, 19, 10)
        ]
    );
    // Selling every piece gives it all back.
    sell_all(&mut w);
    assert_eq!(w.supplies.stock(Side::Defender), 300);
    assert!(w.map.structures().is_empty());
}

#[test]
fn a_line_down_a_column_and_a_short_rest_joins_the_piece_before_it() {
    let mut w = prep_world();
    // 9 cells: 4 + 5, as a rest of 1 is under the shortest line (2).
    let order = line(&w, "sandbags", c(40, 2), c(40, 10));
    step(&mut w, &[Command::new(order)]);
    assert_eq!(w.supplies.stock(Side::Defender), 300 - 45);
    assert_eq!(pieces(&w), [rect(40, 2, 40, 5), rect(40, 6, 40, 10)]);
}

#[test]
fn a_slanted_line_is_paid_for_its_length_and_its_pieces_leave_no_gap() {
    let mut w = prep_world();
    // 6 across, 8 down: 10 cells apart, 11 long; 15 cells of line.
    let order = line(&w, "sandbags", c(10, 2), c(16, 10));
    step(&mut w, &[Command::new(order)]);
    assert_eq!(w.supplies.stock(Side::Defender), 300 - 55);
    let footprints: Vec<Footprint> = w
        .map
        .structures()
        .iter()
        .map(|(_, s)| s.footprint)
        .collect();
    // 4 + 4 + 3 of length.
    assert_eq!(footprints.len(), 3);
    let cells: Vec<Cell> = footprints.iter().flat_map(Footprint::cells).collect();
    assert_eq!(cells, line_cells(c(10, 2), c(16, 10)));
    sell_all(&mut w);
    assert_eq!(w.supplies.stock(Side::Defender), 300);
}

#[test]
fn a_length_out_of_bounds_or_the_wrong_shape_is_refused() {
    let mut w = prep_world();
    let long = line(&w, "sandbags", c(10, 10), c(40, 10));
    assert_eq!(reason(&mut w, long), "Sandbag position: 2 to 30 cells long");
    let short = line(&w, "sandbags", c(10, 10), c(10, 10));
    assert_eq!(
        reason(&mut w, short),
        "Sandbag position: 2 to 30 cells long"
    );
    let mines = line(&w, "minefield", c(10, 10), c(17, 10));
    assert_eq!(reason(&mut w, mines), "Minefield has a fixed size");
    let piece = Order::Build {
        structure: structure(&w, "sandbags"),
        layout: Layout::Piece {
            at: c(10, 10),
            turned: false,
        },
    };
    assert_eq!(reason(&mut w, piece), "Sandbag position is drawn as a line");
}

#[test]
fn a_line_too_dear_is_refused_whole() {
    let mut w = prep_world();
    w.supplies = crate::supplies::Supplies::new(crate::forces::PerSide {
        defender: 100,
        attacker: 0,
    });
    let dear = line(&w, "sandbags", c(10, 1), c(39, 1));
    assert_eq!(
        reason(&mut w, dear),
        "Not enough budget: needs 150, 100 left"
    );
}

#[test]
fn a_line_may_go_on_from_the_end_of_one_of_its_kind_and_not_across_it() {
    let mut w = prep_world();
    let first = line(&w, "sandbags", c(10, 10), c(15, 10));
    step(&mut w, &[Command::new(first)]);
    // On from its end, turning down.
    let on = line(&w, "sandbags", c(15, 10), c(18, 14));
    step(&mut w, &[Command::new(on)]);
    assert_eq!(w.supplies.stock(Side::Defender), 300 - 30 - 30);
    // Not across its middle, and not another kind from its end.
    let across = line(&w, "sandbags", c(12, 8), c(12, 12));
    assert_eq!(reason(&mut w, across), "Overlaps Sandbag position");
    let other = line(&w, "roadblock", c(10, 10), c(10, 14));
    assert_eq!(reason(&mut w, other), "Overlaps Sandbag position");
}

#[test]
fn a_zig_zag_of_slanted_lines_meets_at_its_corners() {
    let mut w = prep_world();
    // Down and back across, three times: each leg leaves the last one's end at a slant.
    for (from, to) in [
        (c(10, 2), c(13, 5)),
        (c(13, 5), c(10, 8)),
        (c(10, 8), c(13, 11)),
    ] {
        let order = line(&w, "sandbags", from, to);
        step(&mut w, &[Command::new(order)]);
    }
    assert_eq!(w.map.structures().len(), 3);
}

#[test]
fn a_line_may_start_a_cell_off_the_end_it_goes_on_from() {
    let mut w = prep_world();
    let first = line(&w, "trench", c(13, 5), c(17, 9));
    step(&mut w, &[Command::new(first)]);
    // From the cell beside its end, back across.
    let on = line(&w, "trench", c(17, 10), c(13, 14));
    step(&mut w, &[Command::new(on)]);
    assert_eq!(w.map.structures().len(), 2);
}
