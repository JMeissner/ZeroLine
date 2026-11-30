//! Supply (plan M7, Decision 5).
//!
//! A border is *crossable* when at least one pair of cells across it is walkable. Over a
//! river, that's only at a bridge or a ford: blowing the bridge cuts the border. A sector
//! is *supplied* when its holder can reach one of its own starting sectors through sectors
//! it holds, over crossable borders. Both are derived: crossability from the ground (on a
//! map change), supply on demand, by a search over the sectors.

use crate::core::grid::Cell;
use crate::core::ids::SectorId;
use crate::map::Map;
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

/// Per sector: whether it's supplied. A search from each side's starting sectors that it
/// still holds, through the sectors it holds, over crossable borders.
pub fn supplied(territory: &Territory, map: &Map) -> Vec<bool> {
    let count = map.sectors.len();
    let mut reached = vec![false; count];
    let mut queue: Vec<SectorId> = (0..count)
        .map(|i| SectorId(u16::try_from(i).expect("sectors fit in u16")))
        .filter(|&s| territory.starting(s, territory.holder(s)))
        .collect();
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
