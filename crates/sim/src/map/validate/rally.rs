//! Checks of the rally points: named uniquely, inside the map, on ground that stays
//! walkable for every kind of unit, and exactly one per sector.

use crate::core::grid::Grid;
use crate::core::math::Vec2;
use crate::map::RallyPoint;
use crate::map::def::MapDef;
use crate::map::destructibles::Destructible;
use crate::map::sectors::Sectors;
use crate::map::terrain::{Ground, Terrain};
use crate::map::validate::{MapProblem, MapSubject};

/// What makes ground unfit for a point every unit must reach for the whole battle: a unit
/// can't stand there, or it's a bridge, which can be blown. `None` when it's fit.
pub fn not_lasting(ground: Ground, destructibles: &[Destructible]) -> Option<String> {
    match ground {
        Ground::Terrain(Terrain::Water) => Some("water".to_owned()),
        Ground::Terrain(Terrain::Ford) => Some("a ford".to_owned()),
        Ground::Building(id) => Some(format!("building \"{}\"", destructibles[id.index()].name)),
        Ground::Bridge(id) => Some(format!("bridge \"{}\"", destructibles[id.index()].name)),
        _ => None,
    }
}

/// The rally points in sector order (complete only when nothing was reported).
pub fn rally_points(
    def: &MapDef,
    sectors: &Sectors,
    destructibles: &[Destructible],
    ground: &Grid<Ground>,
    problems: &mut Vec<MapProblem>,
) -> Vec<RallyPoint> {
    let bounds = ground.bounds();
    let mut per_sector: Vec<Vec<&str>> = vec![Vec::new(); sectors.len()];
    let mut placed: Vec<Option<RallyPoint>> = vec![None; sectors.len()];
    for (i, r) in def.rally_points.iter().enumerate() {
        let mut problem = |problem: String| {
            problems.push(MapProblem {
                subject: MapSubject::RallyPoint(r.name.clone()),
                problem,
            });
        };
        if r.name.trim().is_empty() {
            problems.push(MapProblem::map("a rally point has no name".into()));
            continue;
        }
        if def.rally_points[..i].iter().any(|o| o.name == r.name) {
            problem("name is used twice".into());
        }
        let Vec2 { x, y } = r.at;
        let inside =
            r.at.is_finite() && x >= 0.0 && y >= 0.0 && x < bounds.width && y < bounds.height;
        if !inside {
            problem(format!(
                "at ({x}, {y}) m, outside the map ({} × {} m)",
                bounds.width, bounds.height
            ));
            continue;
        }
        let cell = ground.cell_of(r.at);
        if let Some(what) = not_lasting(*ground.get(cell), destructibles) {
            problem(format!("is on {what}, at tile ({}, {})", cell.x, cell.y));
        }
        let sector = *sectors.grid().get(cell);
        per_sector[sector.index()].push(&r.name);
        placed[sector.index()] = Some(RallyPoint {
            name: r.name.clone(),
            at: r.at,
        });
    }
    for ((_, sector), names) in sectors.iter().zip(&per_sector) {
        let subject = MapSubject::Sector(sector.name.clone());
        match names.as_slice() {
            // A sector without cells is reported already.
            [] if sector.cells == 0 => {}
            [] => problems.push(MapProblem {
                subject,
                problem: "has no rally point".into(),
            }),
            [_] => {}
            more => problems.push(MapProblem {
                subject,
                problem: format!("has {} rally points: {}", more.len(), more.join(", ")),
            }),
        }
    }
    placed.into_iter().flatten().collect()
}
