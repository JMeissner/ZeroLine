//! Checks of the staging points: named uniquely, inside the map, on ground that stays
//! walkable for every kind of unit (like rally points), and at most one per sector.

use crate::core::grid::Grid;
use crate::core::math::Vec2;
use crate::map::RallyPoint;
use crate::map::def::MapDef;
use crate::map::destructibles::Destructible;
use crate::map::sectors::Sectors;
use crate::map::terrain::Ground;
use crate::map::validate::rally::not_lasting;
use crate::map::validate::{MapProblem, MapSubject};

/// Each sector's staging point, in sector order (`None` where it has none).
pub fn staging_points(
    def: &MapDef,
    sectors: &Sectors,
    destructibles: &[Destructible],
    ground: &Grid<Ground>,
    problems: &mut Vec<MapProblem>,
) -> Vec<Option<RallyPoint>> {
    let bounds = ground.bounds();
    let mut per_sector: Vec<Vec<&str>> = vec![Vec::new(); sectors.len()];
    let mut placed: Vec<Option<RallyPoint>> = vec![None; sectors.len()];
    for (i, p) in def.staging_points.iter().enumerate() {
        let mut problem = |problem: String| {
            problems.push(MapProblem {
                subject: MapSubject::StagingPoint(p.name.clone()),
                problem,
            });
        };
        if p.name.trim().is_empty() {
            problems.push(MapProblem::map("a staging point has no name".into()));
            continue;
        }
        if def.staging_points[..i].iter().any(|o| o.name == p.name) {
            problem("name is used twice".into());
        }
        let Vec2 { x, y } = p.at;
        let inside =
            p.at.is_finite() && x >= 0.0 && y >= 0.0 && x < bounds.width && y < bounds.height;
        if !inside {
            problem(format!(
                "at ({x}, {y}) m, outside the map ({} × {} m)",
                bounds.width, bounds.height
            ));
            continue;
        }
        let cell = ground.cell_of(p.at);
        if let Some(what) = not_lasting(*ground.get(cell), destructibles) {
            problem(format!("is on {what}, at tile ({}, {})", cell.x, cell.y));
        }
        let sector = *sectors.grid().get(cell);
        per_sector[sector.index()].push(&p.name);
        placed[sector.index()] = Some(RallyPoint {
            name: p.name.clone(),
            at: p.at,
        });
    }
    for ((_, sector), names) in sectors.iter().zip(&per_sector) {
        if let more @ [_, _, ..] = names.as_slice() {
            problems.push(MapProblem {
                subject: MapSubject::Sector(sector.name.clone()),
                problem: format!("has {} staging points: {}", more.len(), more.join(", ")),
            });
        }
    }
    placed
}
