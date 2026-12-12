//! Bases (plan M24): where a side's squads bought in the assault come from. Derived from the
//! structures that stand, never stored.
//!
//! The player's is its command post. A side without one gets them at the map's entry nearest
//! where they're going, as its waves arrive.

use crate::content::{Content, MovementClass};
use crate::core::math::Vec2;
use crate::forces::Side;
use crate::map::{Footprint, Map, seats};
use crate::mission::Mission;
use crate::setup::WAVE_SIDE;

/// `side`'s command post, if it stands.
pub fn command_post<'m>(map: &'m Map, content: &Content, side: Side) -> Option<&'m Footprint> {
    map.structures()
        .iter()
        .find(|(_, s)| s.side == side && s.standing() && content.structure(s.def).command_post())
        .map(|(_, s)| &s.footprint)
}

/// Where a squad of `side` that moves as `class` appears to go to `to`, or why it can't.
pub fn source(
    map: &Map,
    content: &Content,
    mission: &Mission,
    side: Side,
    class: &MovementClass,
    to: Vec2,
) -> Result<Vec2, String> {
    if let Some(post) = command_post(map, content, side) {
        return beside(map, class, post, to).ok_or_else(|| "The command post is walled in".into());
    }
    if side != WAVE_SIDE || mission.command_post.is_some_and(|p| p.side == side) {
        return Err("No command post".into());
    }
    map.entries
        .iter()
        .map(|e| e.at)
        .min_by(|a, b| nearer(*a, *b, to))
        .ok_or_else(|| "No way onto the map".into())
}

/// The middle of the cell next to `base` nearest `to` that `class` can stand on.
fn beside(map: &Map, class: &MovementClass, base: &Footprint, to: Vec2) -> Option<Vec2> {
    let ground = map.ground();
    seats::ring(base.bounds(), ground.width(), ground.height())
        .into_iter()
        .filter(|&c| class.passable(ground.get(c).kind()))
        .map(|c| map.cell_center(c))
        .min_by(|a, b| nearer(*a, *b, to))
}

fn nearer(a: Vec2, b: Vec2, to: Vec2) -> std::cmp::Ordering {
    let d = |p: Vec2| (p - to).length_squared();
    d(a).total_cmp(&d(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{TestMap, TestWorld, at};

    /// 80 × 80 m with the defender's command post on cells 4–7 × 4–7, and an entry at each
    /// end of the east edge.
    fn world() -> crate::world::World {
        TestWorld::shipped()
            .map(
                TestMap::open(40, 40)
                    .entry("North east", at(79.0, 5.0))
                    .entry("South east", at(79.0, 75.0)),
            )
            .command_post(4, 4)
            .build()
    }

    fn source_of(w: &crate::world::World, side: Side, to: Vec2) -> Result<Vec2, String> {
        let class = w
            .content
            .class_of(w.content.unit_id("rifle_squad").unwrap());
        source(&w.map, &w.content, &w.mission, side, class, to)
    }

    #[test]
    fn a_squad_leaves_the_command_post_on_the_side_it_is_going_to() {
        let w = world();
        assert_eq!(
            source_of(&w, Side::Defender, at(70.0, 13.0)),
            Ok(at(17.0, 13.0))
        );
        assert_eq!(
            source_of(&w, Side::Defender, at(11.0, 70.0)),
            Ok(at(11.0, 17.0))
        );
    }

    #[test]
    fn without_its_command_post_the_player_has_nowhere_to_come_from() {
        let mut w = world();
        crate::testing::clear(&mut w, at(12.0, 12.0));
        assert_eq!(command_post(&w.map, &w.content, Side::Defender), None);
        assert_eq!(
            source_of(&w, Side::Defender, at(70.0, 12.0)),
            Err("No command post".into())
        );
    }

    #[test]
    fn the_attacker_comes_in_at_the_entry_nearest_its_target() {
        let w = world();
        assert_eq!(
            source_of(&w, Side::Attacker, at(20.0, 60.0)),
            Ok(at(79.0, 75.0))
        );
        assert_eq!(
            source_of(&w, Side::Attacker, at(20.0, 10.0)),
            Ok(at(79.0, 5.0))
        );
    }
}
