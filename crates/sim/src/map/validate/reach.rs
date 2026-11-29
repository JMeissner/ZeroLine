//! Flood fills: is each sector in one piece, and can soldiers walk into every sector?

use crate::core::grid::{Cell, Grid};
use crate::core::ids::SectorId;
use crate::map::Entry;
use crate::map::sectors::Sectors;
use crate::map::terrain::Ground;
use crate::map::validate::{MapProblem, MapSubject};

/// The 4-connected pieces of sector `id`, each given by its first cell in row-major order.
pub fn parts(grid: &Grid<SectorId>, id: SectorId) -> Vec<Cell> {
    let mut seen = vec![false; grid.len()];
    let mut parts = Vec::new();
    for (i, &here) in grid.as_slice().iter().enumerate() {
        if here != id || seen[i] {
            continue;
        }
        let start = grid.cell_at(i);
        parts.push(start);
        fill(grid, start, &mut seen, |c| *grid.get(c) == id);
    }
    parts
}

/// Marks every cell reachable from `start` through cells that pass `open` (4-connected).
fn fill<T>(grid: &Grid<T>, start: Cell, seen: &mut [bool], open: impl Fn(Cell) -> bool) {
    let mut stack = vec![start];
    seen[grid.index(start)] = true;
    while let Some(cell) = stack.pop() {
        for next in grid.neighbours4(cell) {
            let i = grid.index(next);
            if !seen[i] && open(next) {
                seen[i] = true;
                stack.push(next);
            }
        }
    }
}

/// Every sector has at least one cell that can be walked to from an entry, with all
/// bridges intact (as they are at load).
pub fn check_reachable(
    sectors: &Sectors,
    ground: &Grid<Ground>,
    entries: &[Entry],
    problems: &mut Vec<MapProblem>,
) {
    if entries.is_empty() {
        return; // already reported
    }
    let mut reached = vec![false; ground.len()];
    for entry in entries {
        let start = ground.cell_of(entry.at);
        if ground.get(start).walkable() && !reached[ground.index(start)] {
            fill(ground, start, &mut reached, |c| ground.get(c).walkable());
        }
    }
    let mut sector_reached = vec![false; sectors.len()];
    for (&id, _) in sectors
        .grid()
        .as_slice()
        .iter()
        .zip(&reached)
        .filter(|&(_, &r)| r)
    {
        sector_reached[id.index()] = true;
    }
    for ((_, sector), reached) in sectors.iter().zip(sector_reached) {
        if !reached {
            problems.push(MapProblem {
                subject: MapSubject::Sector(sector.name.clone()),
                problem: "can't be reached on foot from any entry".into(),
            });
        }
    }
}
