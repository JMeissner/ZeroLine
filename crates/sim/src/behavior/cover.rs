//! The cover search: which cell a soldier stands in when his squad stops, and where in it.
//! Pure.
//!
//! The cells within the unit's cover radius of where he stands, passable for his class and
//! not already anyone's post (a cell holds one soldier, so a trench of six cells holds six),
//! scored `cover(ground) − perMeter × distance` (distance 0 for his own cell, where the post
//! is the spot he stands on). If he holds a zone, only cells inside `within`, his share of
//! it, count, except a fortification's (sandbags, a trench): one dug in reach of his share
//! is his to take, if it gives cover (barbed wire gives none). The best one wins; ties go to the lower cell index. Cover is the same
//! per-ground table the hit chance uses, so "taking cover" and "being harder to hit" are
//! one rule.
//!
//! In a fortification's cell he stands where its `Stand` says: in the middle of a trench's
//! cell, or behind a sandbag line, on his own home's side.

use std::collections::BTreeSet;

use crate::content::{Calibre, CombatRules, Content, MovementClass, Stand};
use crate::core::grid::{Cell, CellRect};
use crate::core::math::{Scalar, Vec2, vec2};
use crate::map::{Footprint, Ground, Map};

/// What the search reads.
pub struct Search<'a> {
    pub map: &'a Map,
    pub class: &'a MovementClass,
    pub rules: &'a CombatRules,
    /// m.
    pub radius: Scalar,
    pub per_meter: Scalar,
    /// The only cells it may pick from, if it's limited (a share of a zone), but for a
    /// fortification's.
    pub within: Option<CellRect>,
}

/// The best post near `pos`, or `None` if every cell in reach is taken (or impassable).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
#[allow(clippy::cast_possible_wrap)] // map sides are at most 1,536 cells
pub fn post(s: &Search<'_>, pos: Vec2, taken: &BTreeSet<Cell>) -> Option<Cell> {
    let ground = s.map.ground();
    let here = s.map.cell_at(pos)?;
    let reach = (s.radius / s.map.cell_size()).ceil() as i32;
    let mut best: Option<(Scalar, Cell)> = None;
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            let Some(cell) = ground.offset(here, dx, dy) else {
                continue;
            };
            let Some(distance) = reaches(s.map, s.radius, s.within, pos, cell) else {
                continue;
            };
            if taken.contains(&cell) {
                continue;
            }
            let kind = ground.get(cell).kind();
            if !s.class.passable(kind) {
                continue;
            }
            // Soldiers pick their spot against small arms, what they meet most.
            let cover = s.rules.cover(kind, Calibre::Small);
            // Outside his share, only a fortification that covers him is worth going to.
            let outside = s
                .within
                .is_some_and(|area| !crate::map::structures::contains(area, cell));
            if outside && cover <= 0.0 {
                continue;
            }
            let score = cover - s.per_meter * distance;
            // Cells come in index order, so keeping the first of equals keeps the lowest.
            if best.is_none_or(|(b, _)| score > b) {
                best = Some((score, cell));
            }
        }
    }
    best.map(|(_, c)| c)
}

/// How far `cell` is from a soldier at `pos` (0 for his own cell), if it's a post he may
/// take: within `radius` (at least the next cell), and inside `within` unless it's a
/// fortification's.
pub fn reaches(
    map: &Map,
    radius: Scalar,
    within: Option<CellRect>,
    pos: Vec2,
    cell: Cell,
) -> Option<Scalar> {
    // In his own cell, the post is where he stands.
    let distance = if map.cell_at(pos) == Some(cell) {
        0.0
    } else {
        (map.cell_center(cell) - pos).length()
    };
    let fortified = matches!(map.ground().get(cell), Ground::Structure { .. });
    let inside = within.is_none_or(|area| crate::map::structures::contains(area, cell));
    (distance <= radius.max(map.cell_size()) && (inside || fortified)).then_some(distance)
}

/// Where a soldier posted in `cell` stands: in a fortification, where it says (the middle of
/// a trench's cell; behind a sandbag line, on the side of `home`); elsewhere where he stands
/// (`pos`) if it's his own cell, else the cell's middle.
pub fn spot(map: &Map, content: &Content, cell: Cell, pos: Vec2, home: Vec2) -> Vec2 {
    let center = map.cell_center(cell);
    let Ground::Structure { id, .. } = *map.ground().get(cell) else {
        return if map.cell_at(pos) == Some(cell) {
            pos
        } else {
            center
        };
    };
    let Some(structure) = map.structure(id) else {
        return center;
    };
    match content.structure(structure.def).stand() {
        Some(Stand::Behind { distance }) => {
            // Inside his cell whatever the map's cell size.
            let distance = distance.min(map.cell_size() * 0.45);
            center + behind(&structure.footprint, center, home) * distance
        }
        Some(Stand::In) | None => center,
    }
}

/// The way across a line footprint toward `home` from `center`, a unit vector (zero for a
/// rectangle or a one-cell line).
#[allow(clippy::cast_precision_loss)] // cell coordinates are small
fn behind(footprint: &Footprint, center: Vec2, home: Vec2) -> Vec2 {
    let Some((from, to)) = footprint.line_ends() else {
        return Vec2::ZERO;
    };
    let along = vec2(
        to.x as Scalar - from.x as Scalar,
        to.y as Scalar - from.y as Scalar,
    )
    .normalize_or_zero();
    let across = vec2(-along.y, along.x);
    if across.dot(home - center) < 0.0 {
        -across
    } else {
        across
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::GroundKind;
    use crate::testing::{TestMap, at, shipped_content};

    fn find(map: &Map, pos: Vec2, taken: &[Cell]) -> Option<Cell> {
        find_within(map, pos, taken, None)
    }

    fn find_within(map: &Map, pos: Vec2, taken: &[Cell], within: Option<CellRect>) -> Option<Cell> {
        let content = shipped_content();
        let rifles = content.unit_id("rifle_squad").unwrap();
        let s = Search {
            map,
            class: content.class_of(rifles),
            rules: content.combat(),
            radius: content.unit(rifles).cover_search,
            per_meter: content.behavior().cover_distance,
            within,
        };
        post(&s, pos, &taken.iter().copied().collect())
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

    /// An open 20 × 20 map with a line of `id` (sandbags, a trench) along row 6, columns
    /// 8–11 (y 12–14 m, x 16–24 m).
    fn dug(id: &str) -> Map {
        use crate::core::events::{Build, EventQueue};
        let content = shipped_content();
        let mut map = Map::load(&TestMap::open(20, 20).build()).unwrap();
        let mut builds = EventQueue::default();
        builds.push(Build {
            def: content.structure_id(id).unwrap(),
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
        map
    }

    #[test]
    fn a_soldier_near_sandbags_takes_his_post_on_them() {
        let content = shipped_content();
        let map = dug("sandbags");
        // Standing 4 m in front of the sandbags, in the open.
        let cell = find(&map, at(19.0, 17.0), &[]).unwrap();
        assert_eq!(cell.y, 6, "{cell:?}");
        assert!((8..=11).contains(&cell.x), "{cell:?}");
        let rules = content.combat();
        let small = |k| rules.cover(k, Calibre::Small);
        assert!(small(map.ground().get(cell).kind()) > small(GroundKind::Open));
        // A cell holds one soldier: the line's four, then the open.
        let mut taken = Vec::new();
        for _ in 0..5 {
            taken.push(find(&map, at(19.0, 17.0), &taken).unwrap());
        }
        assert!(taken[..4].iter().all(|c| c.y == 6), "{taken:?}");
        assert_ne!(taken[4].y, 6, "{taken:?}");
    }

    #[test]
    fn holding_a_zone_he_takes_the_sandbags_in_front_of_it_but_not_the_forest() {
        // His share: rows 8–9 of columns 8–11, a cell behind the sandbags (row 6).
        let share = CellRect {
            min: Cell { x: 8, y: 8 },
            max: Cell { x: 11, y: 9 },
        };
        let map = dug("sandbags");
        let cell = find_within(&map, at(19.0, 17.0), &[], Some(share)).unwrap();
        assert_eq!(cell.y, 6, "{cell:?}");
        // Forest just past his share isn't his.
        let forest = Map::load(&TestMap::rows(&["......TT......"; 9]).build()).unwrap();
        let share = CellRect {
            min: Cell { x: 3, y: 0 },
            max: Cell { x: 4, y: 8 },
        };
        let cell = find_within(&forest, at(9.0, 9.0), &[], Some(share)).unwrap();
        assert!(cell.x <= 4, "{cell:?}");
    }

    #[test]
    fn he_stands_behind_sandbags_on_his_homes_side_and_in_the_middle_of_a_trench() {
        let content = shipped_content();
        let bags = dug("sandbags");
        let cell = Cell { x: 9, y: 6 };
        // The line runs along x at y = 13 m; home to the south, then to the north.
        let south = spot(&bags, &content, cell, at(19.0, 17.0), at(0.0, 40.0));
        assert!((south - at(19.0, 13.7)).length() < 1e-4, "{south:?}");
        let north = spot(&bags, &content, cell, at(19.0, 17.0), at(0.0, 0.0));
        assert!((north - at(19.0, 12.3)).length() < 1e-4, "{north:?}");
        assert_eq!(bags.cell_at(north), Some(cell));
        let trench = dug("trench");
        assert_eq!(
            spot(&trench, &content, cell, at(19.4, 13.9), at(0.0, 40.0)),
            at(19.0, 13.0)
        );
        // In the open, his own cell's post is where he stands; another cell's, its middle.
        let open = Map::load(&TestMap::open(20, 20).build()).unwrap();
        let here = at(19.4, 13.9);
        assert_eq!(spot(&open, &content, cell, here, at(0.0, 40.0)), here);
        assert_eq!(
            spot(&open, &content, Cell { x: 9, y: 7 }, here, at(0.0, 40.0)),
            at(19.0, 15.0)
        );
    }
}
