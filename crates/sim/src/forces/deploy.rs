//! Deploying: spawning the squads bought, in prep where they'll stand. A squad sent to a
//! zone spawns on its slots in its share (squads already in the zone then walk to their
//! narrower shares; squads bought into it in the same tick all spawn on their final
//! shares); one sent into a building spawns around a door and walks in; one sent to a
//! point or a bridge (a setup's defense) spawns around the point, or the bridge's end. An
//! emplaced gun spawns on its point, facing the way it was placed.
//!
//! A squad bought during the assault (`Spawn::At`, plan M24) appears around its side's base
//! instead, on cells nobody stands on, and goes to its target like any squad.

use crate::content::Content;
use crate::core::events::{Deploy, EventQueue, Spawn};
use crate::core::grid::Cell;
use crate::core::ids::{SquadId, UnitDefId};
use crate::core::math::{Vec2, vec2};
use crate::core::rng::Rng;
use crate::forces::spawn::{Flood, claim_radius};
use crate::forces::{Agent, Agents, Forces, PerSide, Squad, SquadOrder, SquadRef, Squads};
use crate::map::{Map, seats};
use crate::output::PresentationEvent;
use crate::zones::{self, Zones};

/// What deploying reads.
#[derive(Clone, Copy)]
pub struct DeployReads<'a> {
    pub zones: &'a Zones,
    pub content: &'a Content,
    pub map: &'a Map,
    pub home: &'a PerSide<Vec2>,
}

/// Spawns each requested squad, in request order: first every squad (so the shares of a
/// zone count every squad bought into it this tick), then their soldiers.
pub fn deploy(
    requests: &EventQueue<Deploy>,
    r: &DeployReads<'_>,
    rng: &mut Rng,
    forces: &mut Forces,
    out: &mut EventQueue<PresentationEvent>,
) {
    let (zones, content, map) = (r.zones, r.content, r.map);
    if requests.is_empty() {
        return;
    }
    let mut spawned: Vec<(SquadId, &Deploy)> = Vec::with_capacity(requests.len());
    for d in requests {
        let placeable = match d.order {
            SquadOrder::HoldZone { zone, .. } => zones.find(zone).is_some(),
            SquadOrder::Garrison { building } => map.intact_building(building).is_some(),
            SquadOrder::MoveTo { .. }
            | SquadOrder::Assault { .. }
            | SquadOrder::Wire { .. }
            | SquadOrder::Emplaced { .. } => true,
            SquadOrder::Hold | SquadOrder::Construct { .. } => false,
        };
        if placeable {
            spawned.push((forces.squads.spawn(Squad::new(d.unit, d.side, d.order)), d));
        }
    }
    for (squad, d) in spawned {
        let unit = content.unit(d.unit);
        if let Spawn::At { at, faces } = d.from {
            let points = beside_base(map, content, d.unit, at, &forces.agents, rng);
            for &p in &points {
                let heading = (faces - p).angle();
                forces
                    .agents
                    .spawn(Agent::new(squad, p, heading, unit.health));
            }
            out.push(PresentationEvent::SquadRecruited {
                squad: SquadRef::of(squad),
                side: d.side,
                unit: d.unit.0,
                at,
            });
            continue;
        }
        let points = on_target(squad, d, r, &forces.squads, rng);
        if points.is_empty() {
            // Nowhere to stand after all (a building with no door its class can use).
            forces.squads.remove(squad);
            continue;
        }
        let facing = match d.order {
            SquadOrder::Emplaced { at, toward } => Some((toward - at).angle()),
            _ => None,
        };
        spawn(forces, squad, &points, unit.health, facing, rng);
    }
}

/// Where the soldiers of `squad` appear when it's bought in prep: where its order sends it.
fn on_target(
    squad: SquadId,
    d: &Deploy,
    r: &DeployReads<'_>,
    squads: &Squads,
    rng: &mut Rng,
) -> Vec<Vec2> {
    let (zones, content, map) = (r.zones, r.content, r.map);
    let unit = content.unit(d.unit);
    match d.order {
        SquadOrder::HoldZone { zone, .. } => {
            let zone = zones.find(zone).expect("checked above");
            let shares = zones::shares_of(zone, zones, squads, content);
            let share = shares
                .iter()
                .find(|(id, _)| *id == squad)
                .map(|&(_, s)| s)
                .expect("the squad holds its zone");
            let class = content.class_of(d.unit);
            let spacing = content.spacing_of(d.unit);
            zones::slots(share, unit.squad_size, spacing, map, class)
        }
        SquadOrder::Garrison { building } => {
            at_door(map, content, d.unit, building, rng).unwrap_or_default()
        }
        SquadOrder::MoveTo { .. } | SquadOrder::Assault { .. } | SquadOrder::Wire { .. } => {
            let point = d
                .order
                .point(d.side, r.home, map)
                .expect("orders with a point");
            map.cell_at(point)
                .map_or_else(Vec::new, |cell| around(map, content, d.unit, cell, rng))
        }
        SquadOrder::Emplaced { at, .. } => map.cell_at(at).map_or_else(Vec::new, |cell| {
            let mut points = around(map, content, d.unit, cell, rng);
            if let Some(first) = points.first_mut() {
                *first = at;
            }
            points
        }),
        SquadOrder::Hold | SquadOrder::Construct { .. } => unreachable!("not deployed"),
    }
}

/// Spawns a soldier on each point, facing `facing` (an emplaced gun) or a random way.
fn spawn(
    forces: &mut Forces,
    squad: SquadId,
    points: &[Vec2],
    health: f32,
    facing: Option<f32>,
    rng: &mut Rng,
) {
    for &p in points {
        let heading = facing.unwrap_or_else(|| rng.angle());
        forces.agents.spawn(Agent::new(squad, p, heading, health));
    }
}

/// A squad's spawn points around `at`: one per free cell its class can stand on, nearest
/// first, with a seeded jitter. A cell is free when nobody stands on it; a wide body also
/// claims the cells around its own. With no room left, the rest appear at `at`.
fn beside_base(
    map: &Map,
    content: &Content,
    unit: UnitDefId,
    at: Vec2,
    agents: &Agents,
    rng: &mut Rng,
) -> Vec<Vec2> {
    let ground = map.ground();
    let claim = claim_radius(content.unit(unit).radius, map.cell_size());
    let mut taken: Vec<Cell> = agents
        .iter()
        .filter_map(|(_, a)| map.cell_at(a.pos))
        .collect();
    let near = |a: Cell, b: Cell| a.x.abs_diff(b.x) <= claim && a.y.abs_diff(b.y) <= claim;
    let start = ground.cell_of(at);
    let mut cells = Flood::new(ground, start, content.class_of(unit), map.cell_size());
    (0..content.unit(unit).squad_size)
        .map(|_| {
            let Some(cell) = cells.find(|&c| !taken.iter().any(|&t| near(c, t))) else {
                return at;
            };
            taken.push(cell);
            let jitter = vec2(rng.range_f32(-0.25, 0.25), rng.range_f32(-0.25, 0.25));
            map.cell_center(cell) + jitter * map.cell_size()
        })
        .collect()
}

/// A squad's spawn points around the first door of `building` its class can stand on: one
/// per free cell, nearest first, with a seeded jitter of up to a quarter cell.
fn at_door(
    map: &Map,
    content: &Content,
    unit: UnitDefId,
    building: crate::core::ids::DestructibleId,
    rng: &mut Rng,
) -> Option<Vec<Vec2>> {
    let class = content.class_of(unit);
    let ground = map.ground();
    let area = map.intact_building(building)?.area;
    let door: Cell = seats::ring(area, ground.width(), ground.height())
        .into_iter()
        .find(|&c| class.passable(ground.get(c).kind()))?;
    Some(around(map, content, unit, door, rng))
}

/// A squad's spawn points around `start`: one per free cell its class can stand on,
/// nearest first, with a seeded jitter of up to a quarter cell.
fn around(map: &Map, content: &Content, unit: UnitDefId, start: Cell, rng: &mut Rng) -> Vec<Vec2> {
    let class = content.class_of(unit);
    if !class.passable(map.ground().get(start).kind()) {
        return Vec::new();
    }
    let size = content.unit(unit).squad_size as usize;
    let cells: Vec<Cell> = Flood::new(map.ground(), start, class, map.cell_size())
        .take(size)
        .collect();
    cells
        .into_iter()
        .map(|c| {
            let jitter = vec2(rng.range_f32(-0.25, 0.25), rng.range_f32(-0.25, 0.25));
            map.cell_center(c) + jitter * map.cell_size()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::events::Deploy;
    use crate::core::ids::DestructibleId;
    use crate::forces::Side;
    use crate::testing::{TestMap, TestWorld, rect};
    use crate::zones::{Zone, ZoneRef};

    #[test]
    fn a_squad_deployed_into_a_zone_spawns_on_its_slots() {
        let mut w = TestWorld::shipped().map(TestMap::open(60, 30)).build();
        let zone = w.zones.insert(Zone {
            side: Side::Defender,
            area: rect(10, 10, 20, 2),
        });
        let mut q = EventQueue::default();
        q.push(Deploy {
            unit: w.content.unit_id("rifle_squad").unwrap(),
            side: Side::Defender,
            order: SquadOrder::hold_zone(ZoneRef::of(zone)),
            from: Spawn::OnTarget,
        });
        deploy(
            &q,
            &DeployReads {
                zones: &w.zones,
                content: &w.content,
                map: &w.map,
                home: &w.mission.home,
            },
            &mut w.rng,
            &mut w.forces,
            &mut EventQueue::default(),
        );
        assert_eq!(w.forces.squads.len(), 1);
        let points: Vec<Vec2> = w.forces.agents.iter().map(|(_, a)| a.pos).collect();
        assert_eq!(points.len(), 10);
        for (i, p) in points.iter().enumerate() {
            assert!(
                (20.0..=60.0).contains(&p.x) && (20.0..=24.0).contains(&p.y),
                "{p:?}"
            );
            for q in &points[i + 1..] {
                assert!((*p - *q).length() >= 1.6, "{p:?} {q:?}");
            }
        }
    }

    #[test]
    fn a_squad_deployed_into_a_building_spawns_at_its_door() {
        let map = TestMap::open(30, 30).building("House", rect(10, 10, 4, 4), 12);
        let mut w = TestWorld::shipped().map(map).build();
        let mut q = EventQueue::default();
        q.push(Deploy {
            unit: w.content.unit_id("mg_team").unwrap(),
            side: Side::Defender,
            order: SquadOrder::Garrison {
                building: DestructibleId(0),
            },
            from: Spawn::OnTarget,
        });
        deploy(
            &q,
            &DeployReads {
                zones: &w.zones,
                content: &w.content,
                map: &w.map,
                home: &w.mission.home,
            },
            &mut w.rng,
            &mut w.forces,
            &mut EventQueue::default(),
        );
        assert_eq!(w.forces.agents.len(), 4);
        for (_, a) in w.forces.agents.iter() {
            let d = (a.pos - crate::core::math::vec2(24.0, 24.0)).length();
            assert!(d < 12.0, "{:?}", a.pos);
            assert_ne!(
                w.map.ground_kind_at(a.pos),
                Some(crate::map::GroundKind::Building)
            );
        }
    }
}
