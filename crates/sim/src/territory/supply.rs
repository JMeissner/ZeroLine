//! Supply (plan M7, Decision 5).
//!
//! A border is *crossable* when at least one pair of cells across it is walkable. Over a
//! river, that's only at a bridge or a ford: blowing the bridge cuts the border. A sector
//! is *supplied* when its holder can reach one of its own starting sectors through sectors
//! it holds, over crossable borders. Both are derived: crossability from the ground (on a
//! map change), supply on demand, by a search over the sectors.

use crate::content::{Content, MovementClass};
use crate::core::grid::Cell;
use crate::core::ids::SectorId;
use crate::map::{Ground, GroundKind, Map, Terrain};
use crate::territory::Territory;

/// Per border, in `Sectors::borders` order: whether a soldier can walk across it.
pub fn crossable(map: &Map) -> Vec<bool> {
    let borders = map.sectors.borders();
    let mut out = vec![false; borders.len()];
    let (sectors, ground) = (map.sectors.grid(), map.ground());
    for y in 0..sectors.height() {
        for x in 0..sectors.width() {
            let here = Cell { x, y };
            if !ground.get(here).walkable() {
                continue;
            }
            let a = *sectors.get(here);
            let east = (x + 1 < sectors.width()).then_some(Cell { x: x + 1, y });
            let south = (y + 1 < sectors.height()).then_some(Cell { x, y: y + 1 });
            for there in [east, south].into_iter().flatten() {
                let b = *sectors.get(there);
                if a == b || !ground.get(there).walkable() {
                    continue;
                }
                let key = (a.min(b), a.max(b));
                if let Ok(i) = borders.binary_search_by_key(&key, |border| (border.a, border.b)) {
                    out[i] = true;
                }
            }
        }
    }
    out
}

/// Per movement class (in content order), per border: whether a unit of that class can
/// cross it. Structures don't count (they're the enemy's, and may be unseen): a cell under
/// one counts as the ground it stands on.
pub fn crossable_by(map: &Map, content: &Content) -> Vec<Vec<bool>> {
    content
        .classes()
        .map(|(_, class)| crossable_for(map, class))
        .collect()
}

/// The kind of ground at `cell` without structures: under one, the terrain (or a bridge,
/// where the terrain is water, since structures never stand on water).
fn lasting(map: &Map, cell: Cell) -> GroundKind {
    match *map.ground().get(cell) {
        Ground::Structure { .. } => match *map.terrain.get(cell) {
            Terrain::Water => GroundKind::Bridge,
            t => Ground::Terrain(t).kind(),
        },
        g => g.kind(),
    }
}

fn crossable_for(map: &Map, class: &MovementClass) -> Vec<bool> {
    let borders = map.sectors.borders();
    let mut out = vec![false; borders.len()];
    let sectors = map.sectors.grid();
    let passable = |c: Cell| class.passable(lasting(map, c));
    for y in 0..sectors.height() {
        for x in 0..sectors.width() {
            let here = Cell { x, y };
            let a = *sectors.get(here);
            let east = (x + 1 < sectors.width()).then_some(Cell { x: x + 1, y });
            let south = (y + 1 < sectors.height()).then_some(Cell { x, y: y + 1 });
            for there in [east, south].into_iter().flatten() {
                let b = *sectors.get(there);
                if a == b || !passable(here) || !passable(there) {
                    continue;
                }
                let key = (a.min(b), a.max(b));
                if let Ok(i) = borders.binary_search_by_key(&key, |border| (border.a, border.b)) {
                    out[i] = true;
                }
            }
        }
    }
    out
}

/// Per sector: whether it's supplied. A search from each side's starting sectors that it
/// still holds, through the sectors it holds, over crossable borders.
pub fn supplied(territory: &Territory, map: &Map) -> Vec<bool> {
    let count = map.sectors.len();
    let sources: Vec<SectorId> = (0..count)
        .map(|i| SectorId(u16::try_from(i).expect("sectors fit in u16")))
        .filter(|&s| territory.starting(s, territory.holder(s)))
        .collect();
    reach(territory, map, sources)
}

/// Per sector: whether `from`'s holder can walk to it from `from` through the sectors it
/// holds, over crossable borders.
pub fn connected(territory: &Territory, map: &Map, from: SectorId) -> Vec<bool> {
    reach(territory, map, vec![from])
}

/// The sectors reached from `sources`, each through the sectors its holder holds.
fn reach(territory: &Territory, map: &Map, mut queue: Vec<SectorId>) -> Vec<bool> {
    let mut reached = vec![false; map.sectors.len()];
    for s in &queue {
        reached[s.index()] = true;
    }
    let borders = map.sectors.borders();
    while let Some(s) = queue.pop() {
        let side = territory.holder(s);
        for (border, _) in borders
            .iter()
            .zip(territory.crossable())
            .filter(|(_, crossable)| **crossable)
        {
            let next = if border.a == s {
                border.b
            } else if border.b == s {
                border.a
            } else {
                continue;
            };
            if !reached[next.index()] && territory.holder(next) == side {
                reached[next.index()] = true;
                queue.push(next);
            }
        }
    }
    reached
}
