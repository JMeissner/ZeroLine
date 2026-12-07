//! The cover search: which cell a soldier stands in when his squad stops. Pure.
//!
//! The cells within the unit's cover radius of where he stands (and inside `within`, his
//! share of a zone, if he holds one), passable for his class and not already a post of his
//! squad, scored `cover(ground) − perMeter × distance` (distance
//! 0 for his own cell, where the post is the spot he stands on). The best
//! one wins; ties go to the lower cell index. Cover is the same per-ground table the hit
//! chance uses, so "taking cover" and "being harder to hit" are one rule.

use crate::content::{Calibre, CombatRules, MovementClass};
use crate::core::grid::{Cell, CellRect};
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
    /// The only cells it may pick from, if it's limited (a share of a zone).
    pub within: Option<CellRect>,
}

/// The best post near `pos`, or `None` if every cell in reach is taken (or impassable).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
#[allow(clippy::cast_possible_wrap)] // map sides are at most 1,536 cells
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
            if s.within
                .is_some_and(|area| !crate::map::structures::contains(area, cell))
            {
                continue;
            }
            let kind = ground.get(cell).kind();
            if !s.class.passable(kind) {
                continue;
            }
            // Soldiers pick their spot against small arms, what they meet most.
            let score = s.rules.cover(kind, Calibre::Small) - s.per_meter * distance;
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
    use crate::map::GroundKind;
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
            within: None,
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

    #[test]
    fn a_soldier_near_sandbags_takes_his_post_on_them() {
        use crate::core::events::{Build, EventQueue};
        use crate::core::grid::CellRect;
        let content = shipped_content();
        let mut map = Map::load(&TestMap::open(20, 20).build()).unwrap();
        let mut builds = EventQueue::default();
        builds.push(Build {
            def: content.structure_id("sandbags").unwrap(),
            side: crate::forces::Side::Defender,
            footprint: crate::map::Footprint::along(CellRect {
                min: Cell { x: 8, y: 6 },
                max: Cell { x: 11, y: 6 },
            }),
            start: crate::core::events::StructureStart::Placed,
        });
        crate::map::build(
            &mut map,
            &content,
            &builds,
            &EventQueue::default(),
            &EventQueue::default(),
            &EventQueue::default(),
            &mut EventQueue::default(),
        );
        // Standing 4 m in front of the sandbags, in the open.
        let cell = find(&map, at(19.0, 17.0), &[]).unwrap();
        assert_eq!(cell.y, 6, "{cell:?}");
        assert!((8..=11).contains(&cell.x), "{cell:?}");
        let rules = content.combat();
        let small = |k| rules.cover(k, Calibre::Small);
        assert!(small(map.ground().get(cell).kind()) > small(GroundKind::Open));
    }
}
