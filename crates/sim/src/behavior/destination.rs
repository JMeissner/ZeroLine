//! Where a squad is going: one place, so arrival slots, flow fields, steering, statuses and
//! the snapshot can't disagree about it.
//!
//! - Routed or falling back: the rally point its state names (a sector's, or its side's
//!   home).
//! - Garrisoning: the building (a multi-cell goal: the cells next to it).
//! - Holding a zone: the zone (a multi-cell goal: its cells), headed for its middle.
//! - Moving or assaulting: its order's target.
//! - Wiring: the bridge's end nearer its side's home.
//! - Holding: nowhere. An emplaced gun: its point while it's towed there, else nowhere,
//!   whatever its state (it never moves).
//!
//! `objective` is where it's headed even while it's stopped (holding at its target, or in
//! contact on the way): flow fields and slots stay put through a pause. `destination` is
//! where it's moving now.

use crate::behavior::SquadState;
use crate::content::Content;
use crate::core::math::{Scalar, Vec2, vec2};
use crate::forces::{PerSide, Squad, SquadOrder};
use crate::map::Map;
use crate::movement::Goal;
use crate::territory::Rally;
use crate::zones::Zones;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Destination {
    pub point: Vec2,
    pub goal: Goal,
}

/// Where the squad is headed, paused or not.
pub fn objective(
    squad: &Squad,
    home: &PerSide<Vec2>,
    zones: &Zones,
    map: &Map,
    content: &Content,
) -> Option<Destination> {
    if content.unit(squad.unit).mobility.emplaced() {
        return match squad.order {
            SquadOrder::Emplaced { at, .. } if squad.state == SquadState::Advancing => {
                to_point(at, map)
            }
            _ => None,
        };
    }
    if let Some(to) = squad.state.rally() {
        let point = match to {
            Rally::Sector(sector) => map.rally_point(sector),
            Rally::Home => home.get(squad.side),
        };
        return to_point(point, map);
    }
    match squad.order {
        SquadOrder::Hold | SquadOrder::Emplaced { .. } => None,
        SquadOrder::HoldZone { zone, .. } => {
            let (id, z) = zones.lookup(zone)?;
            let (min, max) = crate::zones::bounds(z.area, map.cell_size());
            Some(Destination {
                point: (min + max) * 0.5,
                goal: Goal::Zone(id),
            })
        }
        SquadOrder::MoveTo { to } | SquadOrder::Assault { to } => to_point(to, map),
        SquadOrder::Wire { bridge } => to_point(map.bridge_end(bridge, home.get(squad.side)), map),
        SquadOrder::Construct { from, to } => {
            let (_, cell) = map.next_to_build(from, to, squad.side, content)?;
            to_point(map.cell_center(cell), map)
        }
        SquadOrder::Garrison { building } => {
            let area = map.intact_building(building)?.area;
            #[allow(clippy::cast_precision_loss)] // map sides are at most 1,536 cells
            let corner = |x: u32, y: u32| vec2(x as Scalar, y as Scalar) * map.cell_size();
            let middle =
                (corner(area.min.x, area.min.y) + corner(area.max.x + 1, area.max.y + 1)) * 0.5;
            Some(Destination {
                point: middle,
                goal: Goal::Building(building),
            })
        }
    }
}

/// Where the squad is moving now: its objective, unless it has stopped.
pub fn destination(
    squad: &Squad,
    home: &PerSide<Vec2>,
    zones: &Zones,
    map: &Map,
    content: &Content,
) -> Option<Destination> {
    if squad.state.stopped() {
        None
    } else {
        objective(squad, home, zones, map, content)
    }
}

fn to_point(point: Vec2, map: &Map) -> Option<Destination> {
    map.cell_at(point).map(|cell| Destination {
        point,
        goal: Goal::Cell(cell),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::clock::Tick;
    use crate::core::grid::Cell;
    use crate::core::ids::{DestructibleId, UnitDefId};
    use crate::forces::Side;
    use crate::map::Map;
    use crate::testing::{TestMap, at, rect};
    use crate::zones::Zones;

    fn map() -> Map {
        Map::load(
            &TestMap::open(30, 30)
                .building("House", rect(10, 10, 4, 4), 8)
                .build(),
        )
        .unwrap()
    }

    const RALLY: PerSide<Vec2> = PerSide {
        defender: Vec2 { x: 1.0, y: 30.0 },
        attacker: Vec2 { x: 59.0, y: 30.0 },
    };

    fn squad(order: SquadOrder, state: SquadState) -> Squad {
        Squad {
            state,
            ..Squad::new(UnitDefId(0), Side::Attacker, order)
        }
    }

    #[test]
    fn shaken_squads_go_to_their_rally_point_or_home() {
        let map = map();
        let content = crate::testing::shipped_content();
        let order = SquadOrder::MoveTo { to: at(20.0, 20.0) };
        for to in [Rally::Home, Rally::Sector(crate::core::ids::SectorId(0))] {
            for state in [
                SquadState::Routed { since: Tick(0), to },
                SquadState::FallingBack { since: Tick(0), to },
            ] {
                let d = destination(
                    &squad(order, state),
                    &RALLY,
                    &Zones::default(),
                    &map,
                    &content,
                )
                .unwrap();
                match to {
                    Rally::Home => {
                        assert_eq!(d.point, RALLY.attacker);
                        assert_eq!(d.goal, Goal::Cell(Cell { x: 29, y: 15 }));
                    }
                    // The test map's one sector: its rally point is at the west edge.
                    Rally::Sector(_) => {
                        assert_eq!(d.point, at(1.0, 29.0));
                        assert_eq!(d.goal, Goal::Cell(Cell { x: 0, y: 14 }));
                    }
                }
            }
        }
    }

    #[test]
    fn a_garrison_goes_to_its_building_and_holding_goes_nowhere() {
        let map = map();
        let content = crate::testing::shipped_content();
        let house = SquadOrder::Garrison {
            building: DestructibleId(0),
        };
        let d = destination(
            &squad(house, SquadState::Advancing),
            &RALLY,
            &Zones::default(),
            &map,
            &content,
        )
        .unwrap();
        assert_eq!(d.goal, Goal::Building(DestructibleId(0)));
        assert_eq!(d.point, at(24.0, 24.0));
        let hold = squad(SquadOrder::Hold, SquadState::Holding);
        assert_eq!(
            destination(&hold, &RALLY, &Zones::default(), &map, &content),
            None
        );
        // Stopped on the way: no destination, but the objective stays.
        let order = SquadOrder::MoveTo { to: at(20.0, 20.0) };
        let paused = squad(order, SquadState::InContact { until: Tick(9) });
        assert_eq!(
            destination(&paused, &RALLY, &Zones::default(), &map, &content),
            None
        );
        assert_eq!(
            objective(&paused, &RALLY, &Zones::default(), &map, &content).map(|d| d.point),
            Some(at(20.0, 20.0))
        );
    }

    #[test]
    fn a_destroyed_building_is_no_destination() {
        let def = TestMap::open(30, 30).building("House", rect(10, 10, 4, 4), 8);
        let mut map = Map::load(&def.build()).unwrap();
        let content = crate::testing::shipped_content();
        let mut requests = crate::core::events::EventQueue::default();
        requests.push(crate::core::events::Demolish {
            target: DestructibleId(0),
        });
        crate::map::demolish(
            &mut map,
            &crate::testing::shipped_content(),
            &requests,
            &mut crate::core::events::EventQueue::default(),
            &mut crate::core::events::EventQueue::default(),
            &mut crate::core::events::EventQueue::default(),
            &mut crate::core::events::EventQueue::default(),
        );
        let house = SquadOrder::Garrison {
            building: DestructibleId(0),
        };
        assert_eq!(
            destination(
                &squad(house, SquadState::Advancing),
                &RALLY,
                &Zones::default(),
                &map,
                &content
            ),
            None
        );
    }
}
