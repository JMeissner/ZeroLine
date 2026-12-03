//! What needs the loaded map: each sector's terrain, its neighbours, and how far it is on
//! foot from each entry.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::fmt::Write;

use sim::core::grid::{Cell, Grid};
use sim::map::{Map, MapDef, Terrain};

pub fn write(out: &mut String, map: &Map, def: &MapDef) {
    terrain(out, map, def);
    borders(out, map);
    distances(out, map);
}

/// Each sector's share of each terrain, and its buildings.
#[allow(clippy::cast_precision_loss)] // cell counts are small
fn terrain(out: &mut String, map: &Map, def: &MapDef) {
    let sectors = map.sectors.len();
    // Per sector, then the whole map: cells of each terrain.
    let mut counts = vec![[0u32; Terrain::ALL.len()]; sectors + 1];
    let grid = map.sectors.grid();
    for (i, t) in map.terrain.as_slice().iter().enumerate() {
        let sector = grid.get(grid.cell_at(i)).index();
        counts[sector][*t as usize] += 1;
        counts[sectors][*t as usize] += 1;
    }
    let mut houses = vec![0u32; sectors + 1];
    for d in &def.destructibles {
        if matches!(d, sim::map::DestructibleDef::Building { .. }) {
            let a = d.area();
            let middle = Cell {
                x: a.x + a.width / 2,
                y: a.y + a.height / 2,
            };
            houses[grid.get(middle).index()] += 1;
            houses[sectors] += 1;
        }
    }
    let names: Vec<&str> = map
        .sectors
        .iter()
        .map(|(_, s)| s.name.as_str())
        .chain(["(map)"])
        .collect();
    let wide = names.iter().map(|n| n.chars().count()).max().unwrap_or(0);
    let _ = write!(
        out,
        "\nterrain by sector (% of cells)\n  {:wide$}  cells",
        ""
    );
    for t in Terrain::ALL {
        let _ = write!(out, " {:>6}", t.name());
    }
    let _ = writeln!(out, "  buildings");
    for (i, name) in names.iter().enumerate() {
        let total: u32 = counts[i].iter().sum();
        let _ = write!(out, "  {name:wide$} {total:>6}");
        for n in counts[i] {
            let share = 100.0 * f64::from(n) / f64::from(total.max(1));
            let _ = write!(out, " {share:>6.0}");
        }
        let _ = writeln!(out, "  {:>9}", houses[i]);
    }
}

/// Each sector's neighbours, with the length of the shared border.
fn borders(out: &mut String, map: &Map) {
    let _ = write!(out, "\nsector borders (cells along the border)\n");
    for (id, sector) in map.sectors.iter() {
        let next: Vec<String> = map
            .sectors
            .borders()
            .iter()
            .filter_map(|b| {
                let other = if b.a == id {
                    b.b
                } else if b.b == id {
                    b.a
                } else {
                    return None;
                };
                Some(format!("{} {}", map.sectors.get(other).name, b.length))
            })
            .collect();
        let next = if next.is_empty() {
            "no neighbours".to_owned()
        } else {
            next.join(", ")
        };
        let _ = writeln!(out, "  {}: {next}", sector.name);
    }
}

/// From each entry: the walk to each sector's nearest cell and to its rally point.
fn distances(out: &mut String, map: &Map) {
    let _ = write!(
        out,
        "\non foot from each entry (m to the sector's nearest cell / its rally point; water only by bridge or ford)\n"
    );
    let ground = map.ground();
    let walkable = Grid::from_cells(
        ground.width(),
        ground.height(),
        ground.cell_size(),
        ground.as_slice().iter().map(|g| g.walkable()).collect(),
    );
    let cell = f64::from(map.cell_size());
    let sectors = map.sectors.grid();
    for entry in &map.entries {
        let start = ground.cell_of(entry.at);
        let cost = walk(&walkable, start);
        let mut nearest = vec![u64::MAX; map.sectors.len()];
        for (i, c) in cost.iter().enumerate() {
            let s = sectors.get(sectors.cell_at(i)).index();
            nearest[s] = nearest[s].min(*c);
        }
        let to: Vec<String> = map
            .sectors
            .iter()
            .map(|(id, s)| {
                let rally = cost[ground.index(ground.cell_of(map.rally_point(id)))];
                format!(
                    "{} {}/{}",
                    s.name,
                    meters(nearest[id.index()], cell),
                    meters(rally, cell)
                )
            })
            .collect();
        let _ = writeln!(out, "  from {}: {}", entry.name, to.join(", "));
    }
}

/// Thousandths of a cell per straight step and per diagonal one.
const STRAIGHT: u64 = 1000;
const DIAGONAL: u64 = 1414;

/// The cost to walk from `start` to every cell (`u64::MAX`: can't), stepping to the eight
/// neighbours and never cutting a corner past a cell that can't be walked, as movement does.
fn walk(walkable: &Grid<bool>, start: Cell) -> Vec<u64> {
    let mut cost = vec![u64::MAX; walkable.len()];
    let mut queue = BinaryHeap::new();
    cost[walkable.index(start)] = 0;
    queue.push(Reverse((0, walkable.index(start))));
    while let Some(Reverse((c, i))) = queue.pop() {
        if c > cost[i] {
            continue;
        }
        let here = walkable.cell_at(i);
        for (dx, dy) in [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
        ] {
            let Some(next) = walkable.offset(here, dx, dy) else {
                continue;
            };
            let open = |dx, dy| {
                walkable
                    .offset(here, dx, dy)
                    .is_some_and(|n| *walkable.get(n))
            };
            if !*walkable.get(next) || (dx != 0 && dy != 0 && !(open(dx, 0) && open(0, dy))) {
                continue;
            }
            let step = if dx != 0 && dy != 0 {
                DIAGONAL
            } else {
                STRAIGHT
            };
            let j = walkable.index(next);
            if c + step < cost[j] {
                cost[j] = c + step;
                queue.push(Reverse((c + step, j)));
            }
        }
    }
    cost
}

/// `320`, or `none` when it can't be reached.
#[allow(clippy::cast_precision_loss)] // costs are far below 2^52
fn meters(cost: u64, cell: f64) -> String {
    if cost == u64::MAX {
        "none".to_owned()
    } else {
        format!("{:.0}", cost as f64 / STRAIGHT as f64 * cell)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_walk_goes_round_a_wall_without_cutting_its_corner() {
        // 3 × 3, the middle column blocked except at the bottom.
        let cells = vec![true, false, true, true, false, true, true, true, true];
        let grid = Grid::from_cells(3, 3, 2.0, cells);
        let cost = walk(&grid, Cell { x: 0, y: 0 });
        // Down, along the bottom and up: every diagonal would cut the wall's corner.
        assert_eq!(cost[grid.index(Cell { x: 2, y: 0 })], 6 * STRAIGHT);
        assert_eq!(cost[grid.index(Cell { x: 1, y: 0 })], u64::MAX);
    }
}
