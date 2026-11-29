//! The cover search: which cell a soldier stands in when his squad stops. Pure.
//!
//! The cells within the unit's cover radius of where he stands, passable for his class and
//! not already a post of his squad, scored `cover(ground) − perMeter × distance` (distance
//! 0 for his own cell, where the post is the spot he stands on). The best
//! one wins; ties go to the lower cell index. Cover is the same per-ground table the hit
//! chance uses, so "taking cover" and "being harder to hit" are one rule.

use crate::content::{CombatRules, MovementClass};
use crate::core::grid::Cell;
use crate::core::math::{Scalar, Vec2};
use crate::map::Map;

/// What the search reads.
pub struct Search<'a> {
    pub map: &'a Map,
    pub class: &'a MovementClass,
    pub rules: &'a CombatRules,
    /// m.
    pub radius: Scalar,
    pub per_meter: Scalar,
}

/// The best post near `pos`, or `None` if every cell in reach is taken (or impassable).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
#[allow(clippy::cast_possible_wrap)] // map sides are at most 1,024 cells
pub fn post(s: &Search<'_>, pos: Vec2, taken: &[Cell]) -> Option<Cell> {
    let ground = s.map.ground();
    let here = s.map.cell_at(pos)?;
    let reach = (s.radius / s.map.cell_size()).ceil() as i32;
    let mut best: Option<(Scalar, Cell)> = None;
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            let Some(cell) = ground.offset(here, dx, dy) else {
                continue;
            };
            // In his own cell, the post is where he stands.
            let distance = if cell == here {
                0.0
            } else {
                (s.map.cell_center(cell) - pos).length()
            };
            if distance > s.radius.max(s.map.cell_size()) || taken.contains(&cell) {
                continue;
            }
            let kind = ground.get(cell).kind();
            if !s.class.passable(kind) {
                continue;
            }
            let score = s.rules.cover(kind) - s.per_meter * distance;
            // Cells come in index order, so keeping the first of equals keeps the lowest.
            if best.is_none_or(|(b, _)| score > b) {
                best = Some((score, cell));
            }
        }
    }
    best.map(|(_, c)| c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{TestMap, at, shipped_content};

    fn find(map: &Map, pos: Vec2, taken: &[Cell]) -> Option<Cell> {
        let content = shipped_content();
        let rifles = content.unit_id("rifle_squad").unwrap();
        let s = Search {
            map,
            class: content.class_of(rifles),
            rules: content.combat(),
            radius: content.unit(rifles).cover_search,
            per_meter: content.behavior().cover_distance,
        };
        post(&s, pos, taken)
    }

    #[test]
    fn next_to_a_forest_belt_the_post_is_in_the_forest() {
        // Forest in columns 6–7; the soldier stands 6 m west of it.
        let map = Map::load(&TestMap::rows(&["......TT......"; 9]).build()).unwrap();
        let cell = find(&map, at(7.0, 9.0), &[]).unwrap();
        assert_eq!(cell, Cell { x: 6, y: 4 });
    }

    #[test]
    fn in_the_open_the_post_is_where_he_stands() {
        let map = Map::load(&TestMap::open(20, 20).build()).unwrap();
        assert_eq!(find(&map, at(11.0, 13.0), &[]), Some(Cell { x: 5, y: 6 }));
        // Taken: the nearest free cell, the lower index on a tie.
        let taken = [Cell { x: 5, y: 6 }];
        assert_eq!(
            find(&map, at(11.0, 13.0), &taken),
            Some(Cell { x: 5, y: 5 })
        );
    }

    #[test]
    fn water_and_buildings_are_never_posts() {
        let map = Map::load(&TestMap::rows(&["..~~~~~~"; 5]).build()).unwrap();
        let cell = find(&map, at(5.0, 5.0), &[]).unwrap();
        assert!(cell.x < 2, "{cell:?}");
    }
}
