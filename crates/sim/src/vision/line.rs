//! The line of fire: can a soldier at `from` hit one at `to`? Checked on the ground grid
//! (2 m), between the two cells, with both end cells excluded. Walls always hide; trees
//! (`Short` sight) hide only when the two stand farther apart than `shortSight` (within it
//! soldiers in a wood fight each other), and then only trees more than `seeOut` from both
//! ends: a soldier in the fringe of a wood fires out through the trees round him, and is
//! fired back at through them. Whether he's *seen* there is the fog's business: the open
//! sees only the tree line, unless he fires (`vision::flash`).
//!
//! Bresenham between cell centers, always walked from the lower cell index to the higher,
//! so A sees B exactly when B sees A. Integers only, but for the distances.

use crate::content::{Sight, SightRules};
use crate::core::grid::{Cell, Grid};
use crate::core::math::{Scalar, Vec2};
use crate::map::Ground;

/// Whether nothing that hides one from the other stands between `from` and `to`. Outside
/// the map, there's no line.
pub fn line_clear(ground: &Grid<Ground>, sight: &SightRules, from: Vec2, to: Vec2) -> bool {
    let (Some(a), Some(b)) = (ground.try_cell_of(from), ground.try_cell_of(to)) else {
        return false;
    };
    let (a, b) = if ground.index(a) <= ground.index(b) {
        (a, b)
    } else {
        (b, a)
    };
    let distance = (to - from).length();
    let reach = sight.see_out / ground.cell_size();
    let reach2 = reach * reach;
    #[allow(clippy::cast_precision_loss)] // a few thousand cells squared, exact in f32
    let far = |c: Cell, end: Cell| {
        let (dx, dy) = (
            i64::from(c.x) - i64::from(end.x),
            i64::from(c.y) - i64::from(end.y),
        );
        (dx * dx + dy * dy) as Scalar > reach2
    };
    cells_between(a, b).all(|c| match sight.of(ground.get(c).kind()) {
        Sight::Clear => true,
        Sight::Short => distance <= sight.short || !far(c, a) || !far(c, b),
        Sight::Blocked => false,
    })
}

/// The cells of the Bresenham line from `a` to `b`, without `a` and `b`.
#[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)] // map sides are at most 1,536
fn cells_between(a: Cell, b: Cell) -> impl Iterator<Item = Cell> {
    let (x0, y0, x1, y1) = (a.x as i32, a.y as i32, b.x as i32, b.y as i32);
    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let (mut x, mut y, mut err) = (x0, y0, dx + dy);
    std::iter::from_fn(move || {
        if x == x1 && y == y1 {
            return None;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
        Some(Cell {
            x: x as u32,
            y: y as u32,
        })
    })
    .take_while(move |c| (c.x, c.y) != (x1 as u32, y1 as u32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::math::vec2;
    use crate::map::Map;
    use crate::testing::{TestMap, at, rect, shipped_content};
    use proptest::prelude::*;

    fn clear(map: &Map, from: Vec2, to: Vec2) -> bool {
        let content = shipped_content();
        line_clear(map.ground(), &content.combat().sight, from, to)
    }

    #[test]
    fn a_building_between_blocks() {
        let def = TestMap::open(20, 5)
            .building("House", rect(9, 1, 2, 3), 2)
            .build();
        let map = Map::load(&def).unwrap();
        assert!(!clear(&map, at(3.0, 5.0), at(37.0, 5.0)));
        assert!(clear(&map, at(3.0, 1.0), at(37.0, 1.0)));
    }

    #[test]
    fn from_afar_the_fringe_of_a_wood_fires_out_and_deeper_does_not() {
        // Open ground over x = 0–60 m, a wood from x = 60 m; 25 m is the shipped short
        // sight, 10 m its see-out.
        let row = format!("{}{}", ".".repeat(30), "T".repeat(40));
        let map = Map::load(&TestMap::rows(&[row.as_str()]).build()).unwrap();
        let outside = at(1.0, 1.0);
        assert!(clear(&map, outside, at(61.0, 1.0)), "at the edge (cell 30)");
        assert!(clear(&map, outside, at(69.0, 1.0)), "9 m in");
        assert!(!clear(&map, outside, at(73.0, 1.0)), "13 m in");
        assert!(clear(&map, at(50.0, 1.0), at(74.0, 1.0)), "24 m: into it");
    }

    #[test]
    fn two_fringes_fire_across_the_open_between_them() {
        // Woods over x = 0–20 m and 60–80 m: soldiers 8 m into each, 56 m apart.
        let row = format!("{}{}{}", "T".repeat(10), ".".repeat(20), "T".repeat(10));
        let map = Map::load(&TestMap::rows(&[row.as_str()]).build()).unwrap();
        assert!(clear(&map, at(13.0, 1.0), at(69.0, 1.0)));
        assert!(!clear(&map, at(5.0, 1.0), at(69.0, 1.0)), "15 m in");
    }

    #[test]
    fn soldiers_in_a_wood_see_each_other_out_to_the_short_sight() {
        let map = Map::load(&TestMap::rows(&[&"T".repeat(40)]).build()).unwrap();
        assert!(clear(&map, at(13.0, 1.0), at(15.0, 1.0)), "neighbours");
        assert!(clear(&map, at(11.0, 1.0), at(35.0, 1.0)), "24 m");
        assert!(!clear(&map, at(11.0, 1.0), at(39.0, 1.0)), "28 m");
        assert!(!clear(&map, at(11.0, 1.0), at(63.0, 1.0)), "52 m");
    }

    #[test]
    fn a_wall_hides_at_any_distance() {
        let def = TestMap::open(10, 5)
            .building("House", rect(4, 1, 2, 3), 2)
            .build();
        let map = Map::load(&def).unwrap();
        assert!(!clear(&map, at(7.0, 5.0), at(13.0, 5.0)));
    }

    #[test]
    fn the_cells_between_skip_both_ends() {
        let cells: Vec<Cell> = cells_between(Cell { x: 0, y: 0 }, Cell { x: 3, y: 0 }).collect();
        assert_eq!(cells, [Cell { x: 1, y: 0 }, Cell { x: 2, y: 0 }]);
        assert_eq!(
            cells_between(Cell { x: 2, y: 2 }, Cell { x: 2, y: 2 }).count(),
            0
        );
        assert_eq!(
            cells_between(Cell { x: 2, y: 2 }, Cell { x: 3, y: 3 }).count(),
            0
        );
    }

    proptest! {
        #[test]
        fn a_line_is_the_same_both_ways(
            forest in prop::collection::vec(any::<bool>(), 12 * 12),
            ax in 0.0f32..24.0, ay in 0.0f32..24.0, bx in 0.0f32..24.0, by in 0.0f32..24.0,
        ) {
            let rows: Vec<String> = forest
                .chunks(12)
                .map(|r| r.iter().map(|&t| if t { 'T' } else { '.' }).collect())
                .collect();
            let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
            let map = Map::load(&TestMap::rows(&rows).build()).unwrap();
            let (a, b) = (vec2(ax, ay), vec2(bx, by));
            prop_assert_eq!(clear(&map, a, b), clear(&map, b, a));
        }
    }
}
