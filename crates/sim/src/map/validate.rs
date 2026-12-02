//! Every semantic check of a `MapDef`, in one place. `Sim::new` runs it, and so does
//! `harness import-map`, so a hand-edited map file is checked as strictly as an imported one.
//!
//! Problems are collected, not returned at the first one. Later checks are skipped when
//! the things they need (the size, the grids) are broken.

mod placement;
mod rally;
mod reach;
mod staging;
#[cfg(test)]
mod tests;

use std::fmt;

use crate::core::grid::Cell;
use crate::core::ids::SectorId;
use crate::core::math::Scalar;
use crate::map::Map;
use crate::map::def::MapDef;
use crate::map::rows::{self, RowFormat, symbol_char};
use crate::map::sectors::Sectors;
use crate::map::terrain::{Terrain, derive_ground};

/// The largest map, in cells along each side.
pub const MAX_SIDE: u32 = 1024;
const CELL_SIZE: (Scalar, Scalar) = (0.5, 10.0);

/// One thing wrong with a map, and what it's about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapProblem {
    pub subject: MapSubject,
    pub problem: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MapSubject {
    Map,
    Cell(Cell),
    Sector(String),
    Destructible(String),
    Entry(String),
    RallyPoint(String),
    StagingPoint(String),
    Road(String),
}

impl MapProblem {
    pub fn map(problem: String) -> MapProblem {
        MapProblem {
            subject: MapSubject::Map,
            problem,
        }
    }
}

impl fmt::Display for MapProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.subject {
            MapSubject::Map => write!(f, "map: ")?,
            MapSubject::Cell(c) => write!(f, "tile ({}, {}): ", c.x, c.y)?,
            MapSubject::Sector(name) => write!(f, "sector \"{name}\": ")?,
            MapSubject::Destructible(name) => write!(f, "destructible \"{name}\": ")?,
            MapSubject::Entry(name) => write!(f, "entry \"{name}\": ")?,
            MapSubject::RallyPoint(name) => write!(f, "rally point \"{name}\": ")?,
            MapSubject::StagingPoint(name) => write!(f, "staging point \"{name}\": ")?,
            MapSubject::Road(name) => write!(f, "road \"{name}\": ")?,
        }
        f.write_str(&self.problem)
    }
}

/// Checks `def`; on success it can be loaded with `Map::load`.
pub fn validate(def: &MapDef) -> Result<(), Vec<MapProblem>> {
    load(def).map(|_| ())
}

/// Checks `def` and builds the map from it.
pub(super) fn load(def: &MapDef) -> Result<Map, Vec<MapProblem>> {
    let mut problems = Vec::new();
    check_size(def, &mut problems);
    if !problems.is_empty() {
        return Err(problems);
    }

    roads(def, &mut problems);
    let legend = legend(def, &mut problems);
    let sector_keys = sector_keys(def, &mut problems);
    let terrain = legend.and_then(|legend| {
        let lookup = |c: char| legend.iter().find(|(s, _)| *s == c).map(|&(_, t)| t);
        let format = row_format(def, "terrain", &lookup, "in the legend");
        rows::parse(&def.terrain, &format, &mut problems)
    });
    let sector_grid = sector_keys.as_ref().and_then(|keys| {
        let lookup = |c: char| {
            keys.iter()
                .position(|&k| k == c)
                .map(|i| SectorId(u16::try_from(i).expect("keys are single ASCII characters")))
        };
        let format = row_format(def, "sectorGrid", &lookup, "a sector key");
        rows::parse(&def.sector_grid, &format, &mut problems)
    });
    let (Some(terrain), Some(sector_grid), Some(keys)) = (terrain, sector_grid, sector_keys) else {
        return Err(problems);
    };

    let names = keys
        .into_iter()
        .zip(&def.sectors)
        .map(|(key, s)| (key, s.name.clone()))
        .collect();
    let sectors = Sectors::new(names, sector_grid);
    let shaped = check_sector_shapes(&sectors, &mut problems);

    let destructibles = placement::destructibles(def, &terrain, &mut problems);
    let ground = derive_ground(&terrain, &destructibles, &[]);
    placement::bridges_and_buildings(&destructibles, &terrain, &ground, &mut problems);
    let entries = placement::entries(def, &destructibles, &ground, &mut problems);
    let rally_points = rally::rally_points(def, &sectors, &destructibles, &ground, &mut problems);
    let staging_points =
        staging::staging_points(def, &sectors, &destructibles, &ground, &mut problems);
    if shaped {
        reach::check_reachable(&sectors, &ground, &entries, &mut problems);
    }

    if problems.is_empty() {
        Ok(Map {
            name: def.name.clone(),
            terrain,
            sectors,
            seats: crate::map::Seats::new(&destructibles),
            destructibles,
            entries,
            rally_points,
            staging_points,
            structures: crate::map::Structures::default(),
            ground,
            standoff: 1,
        })
    } else {
        Err(problems)
    }
}

/// Each road has two points or more, all inside the map, and a positive width.
#[allow(clippy::cast_precision_loss)] // map sides are at most 1,024 cells
fn roads(def: &MapDef, problems: &mut Vec<MapProblem>) {
    let (w, h) = (
        def.width as Scalar * def.cell_size,
        def.height as Scalar * def.cell_size,
    );
    for road in &def.roads {
        let mut problem = |problem: String| {
            problems.push(MapProblem {
                subject: MapSubject::Road(road.name.clone()),
                problem,
            });
        };
        if road.points.len() < 2 {
            problem(format!(
                "has {} points; a road needs two or more",
                road.points.len()
            ));
        }
        if !(road.width.is_finite() && road.width > 0.0) {
            problem(format!("width must be more than 0 m, got {}", road.width));
        }
        for p in &road.points {
            let inside = p.x.is_finite()
                && p.y.is_finite()
                && (0.0..=w).contains(&p.x)
                && (0.0..=h).contains(&p.y);
            if !inside {
                problem(format!("point ({}, {}) is outside the map", p.x, p.y));
            }
        }
    }
}

fn row_format<'a, T>(
    def: &MapDef,
    grid: &'a str,
    lookup: &'a dyn Fn(char) -> Option<T>,
    unknown: &'a str,
) -> RowFormat<'a, T> {
    RowFormat {
        grid,
        width: def.width,
        height: def.height,
        cell_size: def.cell_size,
        lookup,
        unknown,
    }
}

fn check_size(def: &MapDef, problems: &mut Vec<MapProblem>) {
    if def.name.trim().is_empty() {
        problems.push(MapProblem::map("name is empty".into()));
    }
    for (field, v) in [("width", def.width), ("height", def.height)] {
        if !(1..=MAX_SIDE).contains(&v) {
            problems.push(MapProblem::map(format!(
                "{field} must be between 1 and {MAX_SIDE}, got {v}"
            )));
        }
    }
    let (lo, hi) = CELL_SIZE;
    if !(def.cell_size.is_finite() && (lo..=hi).contains(&def.cell_size)) {
        problems.push(MapProblem::map(format!(
            "cellSize must be between {lo} and {hi}, got {}",
            def.cell_size
        )));
    }
}

/// The legend as `(symbol, terrain)` pairs, or `None` if it's broken.
fn legend(def: &MapDef, problems: &mut Vec<MapProblem>) -> Option<Vec<(char, Terrain)>> {
    let before = problems.len();
    let mut legend: Vec<(char, Terrain)> = Vec::new();
    for entry in &def.legend {
        let Some(symbol) = symbol_char(&entry.symbol) else {
            problems.push(MapProblem::map(format!(
                "legend symbol \"{}\" must be one printable ASCII character",
                entry.symbol
            )));
            continue;
        };
        if legend.iter().any(|&(s, _)| s == symbol) {
            problems.push(MapProblem::map(format!("legend uses \"{symbol}\" twice")));
        }
        if legend.iter().any(|&(_, t)| t == entry.terrain) {
            problems.push(MapProblem::map(format!(
                "legend lists {} twice",
                entry.terrain.name()
            )));
        }
        legend.push((symbol, entry.terrain));
    }
    (problems.len() == before).then_some(legend)
}

/// The sector keys in file order, or `None` if the sector list is broken.
fn sector_keys(def: &MapDef, problems: &mut Vec<MapProblem>) -> Option<Vec<char>> {
    let before = problems.len();
    if def.sectors.is_empty() {
        problems.push(MapProblem::map("has no sectors".into()));
    }
    if def.sectors.len() > usize::from(u16::MAX) {
        problems.push(MapProblem::map("has too many sectors".into()));
    }
    let mut keys: Vec<char> = Vec::new();
    for (i, sector) in def.sectors.iter().enumerate() {
        let subject = MapSubject::Sector(sector.name.clone());
        if sector.name.trim().is_empty() {
            problems.push(MapProblem::map(format!(
                "the sector with key \"{}\" has no name",
                sector.key
            )));
        } else if def.sectors[..i].iter().any(|s| s.name == sector.name) {
            problems.push(MapProblem {
                subject: subject.clone(),
                problem: "name is used twice".into(),
            });
        }
        let Some(key) = symbol_char(&sector.key) else {
            problems.push(MapProblem {
                subject,
                problem: format!(
                    "key \"{}\" must be one printable ASCII character",
                    sector.key
                ),
            });
            continue;
        };
        if let Some(first) = keys.iter().position(|&k| k == key) {
            problems.push(MapProblem {
                subject,
                problem: format!("uses key \"{key}\", like \"{}\"", def.sectors[first].name),
            });
        }
        keys.push(key);
    }
    (problems.len() == before).then_some(keys)
}

/// Every sector has cells, all in one 4-connected piece. Returns whether that holds.
fn check_sector_shapes(sectors: &Sectors, problems: &mut Vec<MapProblem>) -> bool {
    let before = problems.len();
    for (id, sector) in sectors.iter() {
        let subject = MapSubject::Sector(sector.name.clone());
        if sector.cells == 0 {
            problems.push(MapProblem {
                subject,
                problem: "no cells".into(),
            });
            continue;
        }
        let parts = reach::parts(sectors.grid(), id);
        if let [_, second, ..] = parts.as_slice() {
            problems.push(MapProblem {
                subject,
                problem: format!(
                    "split into {} parts; a second part starts at tile ({}, {})",
                    parts.len(),
                    second.x,
                    second.y
                ),
            });
        }
    }
    problems.len() == before
}
