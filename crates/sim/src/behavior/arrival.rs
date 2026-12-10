//! Where moving squads stop: formation slots, derived from the squads' objectives each tick
//! (`behavior::objective`: an order's target, or a rally point), never stored.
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
//!
//! A squad holding a zone gets its share of the zone instead (`zones::shares`), and one slot
//! per soldier spread over it (`zones::slots`): its k-th soldier in store order stands on
//! its k-th slot.

use std::collections::BTreeMap;

use slotmap::SecondaryMap;

use crate::behavior::destination::{Destination, objective};
use crate::content::{Content, MovementClass};
use crate::core::grid::Cell;
use crate::core::ids::{SquadId, ZoneId};
use crate::core::math::{Scalar, Vec2};
use crate::forces::{PerSide, Rosters, Squads};
use crate::map::{CellArea, Map};
use crate::movement::Goal;
use crate::zones::{self, Zones, hex_points};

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

/// A squad's part of the zone it holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Share {
    pub zone: ZoneId,
    /// Its strip of the zone.
    pub area: CellArea,
    /// Where each soldier stands, by its index in the squad (store order).
    pub slots: Vec<Vec2>,
}

impl Share {
    /// The slot of the squad's `k`-th soldier (the last slot for a soldier beyond them).
    pub fn slot(&self, k: usize) -> Option<Vec2> {
        self.slots.get(k).or(self.slots.last()).copied()
    }
}

/// Every squad's slot and share for this tick. Built once, before `update_squads`, and
/// refreshed after it (`refresh`): a squad that broke or rallied heads somewhere else.
pub struct Arrivals {
    /// Each squad's objective, in store order: what the slots were made from.
    objectives: Vec<(SquadId, Option<Destination>)>,
    slots: SecondaryMap<SquadId, Slot>,
    shares: SecondaryMap<SquadId, Share>,
}

/// What `Arrivals` reads besides the squads.
pub struct Bearings<'a> {
    pub home: &'a PerSide<Vec2>,
    pub zones: &'a Zones,
    /// How many soldiers each squad has.
    pub rosters: &'a Rosters,
    pub content: &'a Content,
    pub map: &'a Map,
}

impl Arrivals {
    pub fn new(squads: &Squads, g: &Bearings<'_>) -> Arrivals {
        let objectives = objectives(squads, g);
        Arrivals {
            slots: slots(squads, &objectives, g),
            objectives,
            shares: shares(squads, g.zones, g.rosters, g.content, g.map),
        }
    }

    /// Makes the slots again if any squad's objective changed since they were made (its
    /// state changed: it broke, or rallied). Shares follow the orders, which didn't change.
    pub fn refresh(&mut self, squads: &Squads, g: &Bearings<'_>) {
        let objectives = objectives(squads, g);
        if objectives != self.objectives {
            self.slots = slots(squads, &objectives, g);
            self.objectives = objectives;
        }
    }

    /// The slot of a squad headed for a point.
    pub fn slot(&self, squad: SquadId) -> Option<&Slot> {
        self.slots.get(squad)
    }

    /// The share of a squad holding a zone.
    pub fn share(&self, squad: SquadId) -> Option<&Share> {
        self.shares.get(squad)
    }
}

fn objectives(squads: &Squads, g: &Bearings<'_>) -> Vec<(SquadId, Option<Destination>)> {
    squads
        .iter()
        .map(|(id, squad)| (id, objective(squad, g.home, g.zones, g.map, g.content)))
        .collect()
}

/// The slots of the squads headed for a point, around each target in store order.
#[allow(clippy::cast_precision_loss)] // squad sizes are at most 50
fn slots(
    squads: &Squads,
    objectives: &[(SquadId, Option<Destination>)],
    g: &Bearings<'_>,
) -> SecondaryMap<SquadId, Slot> {
    let (content, map) = (g.content, g.map);
    // Squads by target cell, in store order.
    let mut groups: BTreeMap<Cell, Vec<(SquadId, Vec2)>> = BTreeMap::new();
    for &(id, d) in objectives {
        if let Some(d) = d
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
    slots
}

/// Every zone holder's share and slots. `rosters` says how many soldiers each squad has (a
/// squad without a roster yet has its full size).
fn shares(
    squads: &Squads,
    zones: &Zones,
    rosters: &Rosters,
    content: &Content,
    map: &Map,
) -> SecondaryMap<SquadId, Share> {
    let mut holders: SecondaryMap<ZoneId, Vec<(SquadId, u32)>> = SecondaryMap::new();
    for (id, squad) in squads.iter() {
        if let Some(zone) = squad.order.zone()
            && let Some(zone) = zones.find(zone)
            && let Some(list) = holders.entry(zone)
        {
            let size = content.unit(squad.unit).squad_size;
            list.or_default().push((id, size));
        }
    }
    let mut out = SecondaryMap::new();
    for (zone, list) in &holders {
        let area = zones.get(zone).expect("a live zone").area;
        for (id, share) in zones::shares(area, list) {
            let unit = squads.get(id).expect("a holder").unit;
            let count = rosters.get(id).map_or(content.unit(unit).squad_size, |r| {
                u32::try_from(r.members.len()).expect("squads are small")
            });
            let slots = zones::slots(
                share,
                count,
                content.spacing_of(unit),
                map,
                content.class_of(unit),
            );
            out.insert(
                id,
                Share {
                    zone,
                    area: share,
                    slots,
                },
            );
        }
    }
    out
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forces::{Side, Squad, SquadOrder};
    use crate::testing::{HOME, TestMap, at, shipped_content};

    fn arrivals(squads: &Squads, content: &Content, map: &Map) -> Arrivals {
        let (zones, rosters) = (Zones::default(), Rosters::default());
        Arrivals::new(
            squads,
            &Bearings {
                home: &HOME,
                zones: &zones,
                rosters: &rosters,
                content,
                map,
            },
        )
    }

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
        let armor = squads.spawn(moving("apc", at(50.0, 50.0), &content));
        let a = arrivals(&squads, &content, &map);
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
        let a = arrivals(&squads, &content, &map);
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
