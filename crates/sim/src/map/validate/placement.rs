//! Checks of what's placed on the terrain: destructibles and entry points.

use std::cmp::Ordering;

use crate::core::grid::{Cell, CellRect, Grid};
use crate::core::math::{Bounds, Vec2};
use crate::map::Entry;
use crate::map::def::{DestructibleDef, MapDef};
use crate::map::destructibles::{Destructible, DestructibleKind, cell_rect};
use crate::map::terrain::{Ground, Terrain};
use crate::map::validate::{MapProblem, MapSubject};

/// The destructibles whose area lies inside the map, after checking names, areas, overlaps,
/// `hp` and `capacity`. (Only those can be stamped onto the ground for the later checks.)
pub fn destructibles(
    def: &MapDef,
    terrain: &Grid<Terrain>,
    problems: &mut Vec<MapProblem>,
) -> Vec<Destructible> {
    let mut placed: Vec<Destructible> = Vec::new();
    for (i, d) in def.destructibles.iter().enumerate() {
        let name = d.name();
        let mut problem = |problem: String| {
            problems.push(MapProblem {
                subject: MapSubject::Destructible(name.to_owned()),
                problem,
            });
        };
        if name.trim().is_empty() {
            problems.push(MapProblem::map(format!("a {} has no name", kind_name(d))));
            continue;
        }
        if def.destructibles[..i].iter().any(|o| o.name() == name) {
            problem("name is used twice".into());
        }
        if !(d.hp().is_finite() && d.hp() > 0.0) {
            problem(format!("hp must be a positive number, got {}", d.hp()));
        }
        if let DestructibleDef::Building { capacity: 0, .. } = d {
            problem("capacity must be at least 1".into());
        }
        let area = d.area();
        if area.width == 0 || area.height == 0 {
            problem(format!(
                "area must be at least 1 × 1 cells, got {} × {}",
                area.width, area.height
            ));
            continue;
        }
        let inside = u64::from(area.x) + u64::from(area.width) <= u64::from(terrain.width())
            && u64::from(area.y) + u64::from(area.height) <= u64::from(terrain.height());
        if !inside {
            problem("lies partly outside the map".into());
            continue;
        }
        let rect = cell_rect(area);
        for other in &placed {
            if overlap(rect, other.area) {
                problem(format!("overlaps \"{}\"", other.name));
            }
        }
        placed.push(Destructible::from_def(d));
    }
    placed
}

fn kind_name(d: &DestructibleDef) -> &'static str {
    match d {
        DestructibleDef::Bridge { .. } => "bridge",
        DestructibleDef::Building { .. } => "building",
    }
}

fn overlap(a: CellRect, b: CellRect) -> bool {
    a.min.x <= b.max.x && b.min.x <= a.max.x && a.min.y <= b.max.y && b.min.y <= a.max.y
}

fn cells(rect: CellRect) -> impl Iterator<Item = Cell> {
    (rect.min.y..=rect.max.y)
        .flat_map(move |y| (rect.min.x..=rect.max.x).map(move |x| Cell { x, y }))
}

/// A bridge spans water and reaches land at both short ends; a building stands on land.
pub fn bridges_and_buildings(
    destructibles: &[Destructible],
    terrain: &Grid<Terrain>,
    ground: &Grid<Ground>,
    problems: &mut Vec<MapProblem>,
) {
    for d in destructibles {
        let mut problem = |problem: String| {
            problems.push(MapProblem {
                subject: MapSubject::Destructible(d.name.clone()),
                problem,
            });
        };
        match d.kind {
            DestructibleKind::Bridge => {
                if !cells(d.area).any(|c| *terrain.get(c) == Terrain::Water) {
                    problem("has no water under it".into());
                }
                let Some(ends) = bridge_ends(d.area) else {
                    problem(
                        "is as long as it is wide; a bridge must be longer than it is wide".into(),
                    );
                    continue;
                };
                for (side, end) in ends {
                    match end {
                        Some(end)
                            if end.max.x < terrain.width() && end.max.y < terrain.height() =>
                        {
                            if !cells(end).all(|c| ground.get(c).walkable()) {
                                problem(format!("doesn't reach land on its {side} end"));
                            }
                        }
                        _ => problem(format!("its {side} end is at the map edge")),
                    }
                }
            }
            DestructibleKind::Building { .. } => {
                let wet = cells(d.area)
                    .filter(|&c| matches!(terrain.get(c), Terrain::Water | Terrain::Ford))
                    .count();
                if wet > 0 {
                    problem(format!("{wet} of its cells are water or ford"));
                }
            }
        }
    }
}

/// The row or column of cells just past each short end of a bridge, named by compass side.
/// `None` for an end past the map's west or north edge; the caller checks the other two.
/// `None` overall for a square bridge, which has no long axis.
fn bridge_ends(area: CellRect) -> Option<[(&'static str, Option<CellRect>); 2]> {
    let width = area.max.x - area.min.x + 1;
    let height = area.max.y - area.min.y + 1;
    let column = |x: u32| CellRect {
        min: Cell { x, y: area.min.y },
        max: Cell { x, y: area.max.y },
    };
    let row = |y: u32| CellRect {
        min: Cell { x: area.min.x, y },
        max: Cell { x: area.max.x, y },
    };
    match width.cmp(&height) {
        Ordering::Greater => Some([
            ("west", area.min.x.checked_sub(1).map(column)),
            ("east", Some(column(area.max.x + 1))),
        ]),
        Ordering::Less => Some([
            ("north", area.min.y.checked_sub(1).map(row)),
            ("south", Some(row(area.max.y + 1))),
        ]),
        Ordering::Equal => None,
    }
}

/// Entry points: named uniquely, inside the map, on ground a soldier can stand on.
pub fn entries(
    def: &MapDef,
    destructibles: &[Destructible],
    ground: &Grid<Ground>,
    problems: &mut Vec<MapProblem>,
) -> Vec<Entry> {
    if def.entries.is_empty() {
        problems.push(MapProblem::map("has no entries".into()));
    }
    let bounds = ground.bounds();
    let mut entries = Vec::new();
    for (i, e) in def.entries.iter().enumerate() {
        let mut problem = |problem: String| {
            problems.push(MapProblem {
                subject: MapSubject::Entry(e.name.clone()),
                problem,
            });
        };
        if e.name.trim().is_empty() {
            problems.push(MapProblem::map("an entry has no name".into()));
            continue;
        }
        if def.entries[..i].iter().any(|o| o.name == e.name) {
            problem("name is used twice".into());
        }
        let Vec2 { x, y } = e.at;
        let inside =
            e.at.is_finite() && x >= 0.0 && y >= 0.0 && x < bounds.width && y < bounds.height;
        if !inside {
            problem(format!(
                "at ({x}, {y}) m, outside the map ({} × {} m)",
                bounds.width, bounds.height
            ));
            continue;
        }
        let cell = ground.cell_of(e.at);
        let what = match *ground.get(cell) {
            Ground::Terrain(Terrain::Water) => Some("water".to_owned()),
            Ground::Building(id) => {
                Some(format!("building \"{}\"", destructibles[id.index()].name))
            }
            _ => None,
        };
        if let Some(what) = what {
            problem(format!("at tile ({}, {}), which is {what}", cell.x, cell.y));
        }
        entries.push(Entry {
            name: e.name.clone(),
            at: e.at,
        });
    }
    entries
}

/// Air entries (plan M15, Decision 7): named, each name once, on the map. Any ground: a
/// plane flies over it. Whether one is at the edge is the map source's warning.
pub fn air_entries(def: &MapDef, problems: &mut Vec<MapProblem>, bounds: Bounds) -> Vec<Entry> {
    let mut out = Vec::new();
    for (i, e) in def.air_entries.iter().enumerate() {
        let mut problem = |problem: String| {
            problems.push(MapProblem {
                subject: MapSubject::AirEntry(e.name.clone()),
                problem,
            });
        };
        if e.name.trim().is_empty() {
            problems.push(MapProblem::map("an air entry has no name".into()));
            continue;
        }
        if def.air_entries[..i].iter().any(|o| o.name == e.name) {
            problem("name is used twice".into());
        }
        let Vec2 { x, y } = e.at;
        let inside =
            e.at.is_finite() && x >= 0.0 && y >= 0.0 && x <= bounds.width && y <= bounds.height;
        if !inside {
            problem(format!(
                "at ({x}, {y}) m, outside the map ({} × {} m)",
                bounds.width, bounds.height
            ));
            continue;
        }
        out.push(Entry {
            name: e.name.clone(),
            at: e.at,
        });
    }
    out
}
