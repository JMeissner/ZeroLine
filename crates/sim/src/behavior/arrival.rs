//! Where moving squads stop: formation slots, derived from the squads' objectives each tick
//! (`behavior::objective`: an order's target, or the rally point), never stored.
//!
//! Squads headed for the same cell share its flow field, but each gets its own slot around
//! the target: the first in setup (store) order at the target itself, the rest on hex
//! rings around it, one squad width apart. A slot the squad's class can't stand on, or
//! can't reach in a straight line from the target, is skipped. A squad follows the shared
//! field until it's inside the formation and can see its slot, walks straight to it, and
//! eases to a stop within its own arrival radius (`spacing × √squadSize / 2`).
//!
//! Without slots, fifty squads sent to one point crush into a line along the road they came
//! in on, and only the first ever arrives.

use std::collections::BTreeMap;

use slotmap::SecondaryMap;

use crate::behavior::destination::objective;
use crate::content::{Content, MovementClass};
use crate::core::grid::Cell;
use crate::core::ids::SquadId;
use crate::core::math::{Scalar, TAU, Vec2};
use crate::forces::{PerSide, Squads};
use crate::map::Map;
use crate::movement::Goal;

/// One squad's place in the formation at its target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    /// Where the squad stops.
    pub point: Vec2,
    /// Within this distance of `point` its soldiers ease to a stop.
    pub radius: Scalar,
    /// The target everyone in the formation was ordered to.
    pub target: Vec2,
    /// The whole formation's radius around `target`.
    pub formation: Scalar,
}

pub struct Arrivals {
    slots: SecondaryMap<SquadId, Slot>,
}

/// The furthest ring tried before a formation gives up on finding room (then the rest share
/// the target).
const MAX_RINGS: u32 = 12;

impl Arrivals {
    #[allow(clippy::cast_precision_loss)] // squad sizes are at most 50
    pub fn new(squads: &Squads, rally: &PerSide<Vec2>, content: &Content, map: &Map) -> Arrivals {
        // Squads by target cell, in store order.
        let mut groups: BTreeMap<Cell, Vec<(SquadId, Vec2)>> = BTreeMap::new();
        for (id, squad) in squads.iter() {
            if let Some(d) = objective(squad, rally, map)
                && let Goal::Cell(cell) = d.goal
            {
                groups.entry(cell).or_default().push((id, d.point));
            }
        }

        let radius_of = |id: SquadId| {
            let unit = squads.get(id).expect("listed above").unit;
            let size = content.unit(unit).squad_size as Scalar;
            content.spacing_of(unit) * size.sqrt() / 2.0
        };
        let mut slots = SecondaryMap::new();
        for members in groups.values() {
            let target = members[0].1;
            let width = members
                .iter()
                .map(|&(id, _)| 2.0 * radius_of(id) + content.steering().separation_gap)
                .fold(0.0, Scalar::max);
            let mut candidates = hex_points(target, width);
            let mut points = Vec::with_capacity(members.len());
            for &(id, _) in members {
                let class = content.class_of(squads.get(id).expect("listed above").unit);
                let point = candidates
                    .by_ref()
                    .find(|&p| clear(map, class, target, p))
                    .unwrap_or(target);
                points.push((id, point));
            }
            let formation = points
                .iter()
                .map(|&(id, p)| (p - target).length() + radius_of(id))
                .fold(0.0, Scalar::max);
            for (id, point) in points {
                let slot = Slot {
                    point,
                    radius: radius_of(id),
                    target,
                    formation,
                };
                slots.insert(id, slot);
            }
        }
        Arrivals { slots }
    }

    /// The slot of a squad headed for a point.
    pub fn slot(&self, squad: SquadId) -> Option<&Slot> {
        self.slots.get(squad)
    }
}

/// Whether the straight line from `from` to `to` stays on ground `class` can enter.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
#[allow(clippy::cast_precision_loss)]
pub fn clear(map: &Map, class: &MovementClass, from: Vec2, to: Vec2) -> bool {
    let length = (to - from).length();
    // Samples every half cell, both ends included.
    let steps = (length / (map.cell_size() * 0.5)) as u32 + 1;
    (0..=steps).all(|i| {
        let p = from.lerp(to, i as Scalar / steps as Scalar);
        map.ground_kind_at(p).is_some_and(|k| class.passable(k))
    })
}

/// The target, then hex rings around it, `spacing` apart, in a fixed order.
fn hex_points(center: Vec2, spacing: Scalar) -> impl Iterator<Item = Vec2> {
    std::iter::once(center).chain((1..=MAX_RINGS).flat_map(move |ring| {
        (0..6).flat_map(move |side| {
            #[allow(clippy::cast_precision_loss)] // small counts
            let corner = |s: u32| Vec2::from_angle(TAU * s as Scalar / 6.0);
            let (a, b) = (corner(side), corner(side + 1));
            (0..ring).map(move |step| {
                #[allow(clippy::cast_precision_loss)]
                let t = step as Scalar / ring as Scalar;
                #[allow(clippy::cast_precision_loss)]
                let r = ring as Scalar * spacing;
                center + a.lerp(b, t) * r
            })
        })
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forces::{Side, Squad, SquadOrder};
    use crate::testing::{RALLY, TestMap, at, shipped_content};

    fn moving(unit: &str, to: Vec2, content: &Content) -> Squad {
        Squad::new(
            content.unit_id(unit).unwrap(),
            Side::Attacker,
            SquadOrder::MoveTo { to },
        )
    }

    #[test]
    fn a_lone_squad_stops_at_its_target() {
        let content = shipped_content();
        let map = Map::load(&TestMap::open(50, 50).build()).unwrap();
        let mut squads = Squads::default();
        let rifles = squads.spawn(moving("rifle_squad", at(10.0, 10.0), &content));
        let armor = squads.spawn(moving("light_armor", at(50.0, 50.0), &content));
        let a = Arrivals::new(&squads, &RALLY, &content, &map);
        let slot = a.slot(rifles).unwrap();
        assert_eq!(slot.point, at(10.0, 10.0));
        // 1.6 m × √10 / 2
        assert!((slot.radius - 2.5298).abs() < 1e-3);
        // A vehicle needs 2 × 1.5 + 0.3 = 3.3 m: 3.3 × √2 / 2.
        assert!((a.slot(armor).unwrap().radius - 2.3335).abs() < 1e-3);
    }

    #[test]
    fn squads_sharing_a_target_get_their_own_slots_on_passable_ground() {
        let content = shipped_content();
        // Water west of x = 20 m.
        let map = Map::load(&TestMap::rows(&["~~~~~~~~~~.........................."; 36]).build())
            .unwrap();
        let mut squads = Squads::default();
        let ids: Vec<SquadId> = (0..7)
            .map(|_| squads.spawn(moving("rifle_squad", at(26.0, 36.0), &content)))
            .collect();
        let a = Arrivals::new(&squads, &RALLY, &content, &map);
        let points: Vec<Vec2> = ids.iter().map(|&id| a.slot(id).unwrap().point).collect();
        assert_eq!(points[0], at(26.0, 36.0));
        for (i, p) in points.iter().enumerate() {
            assert!(p.x >= 20.0, "slot {i} at {p:?} is in the water");
            for q in &points[i + 1..] {
                assert!((*p - *q).length() > 5.0, "{p:?} {q:?}");
            }
        }
        let formation = a.slot(ids[0]).unwrap().formation;
        assert!(
            points
                .iter()
                .all(|p| (*p - at(26.0, 36.0)).length() < formation)
        );
    }
}
