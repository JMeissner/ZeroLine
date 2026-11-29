//! The sectors layer: polygons and rectangles, rasterized to a grid of sector keys.
//! Gaps and overlaps are reported with a count and their first tile.

use std::collections::BTreeMap;

use sim::map::SectorDef;

use super::Frame;
use super::objects::{check_names, check_object, object_ref, sorted};
use crate::import_map::raster::{Px, cells_inside, rectangle};
use crate::import_map::report::{ImportProblem, ObjectIndex, Place};
use crate::import_map::tiled::{Layer, Object, Shape};

/// Sector keys, assigned in object-ID order.
const SECTOR_KEYS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

/// The key and name of the stand-in sector that fills gaps, so the other checks can run.
const NO_SECTOR: (&str, &str) = ("?", "(no sector)");

pub struct SectorLayer {
    pub defs: Vec<SectorDef>,
    pub grid: Vec<String>,
    /// Whether the layer converted without problems.
    pub ok: bool,
}

/// Which sector (by index) owns each cell, and the cells claimed twice.
struct Coverage {
    owner: Vec<Option<usize>>,
    /// (first owner, later sector) → (cells, first tile).
    overlaps: BTreeMap<(usize, usize), (u32, (u32, u32))>,
}

pub fn sectors(
    layer: Option<&Layer>,
    frame: &Frame,
    index: &mut ObjectIndex,
    problems: &mut Vec<ImportProblem>,
) -> SectorLayer {
    let before = problems.len();
    let objects = sorted(layer);
    check_names(&objects, Place::Sectors, problems);
    if objects.len() > SECTOR_KEYS.len() {
        problems.push(ImportProblem::at(
            Place::Sectors,
            format!(
                "has {} sectors; a map can have at most {}",
                objects.len(),
                SECTOR_KEYS.len()
            ),
        ));
    }
    if layer.is_some() && objects.is_empty() {
        problems.push(ImportProblem::at(Place::Sectors, "has no sectors"));
    }

    let (width, height) = (frame.width, frame.height);
    let mut coverage = Coverage {
        owner: vec![None; width as usize * height as usize],
        overlaps: BTreeMap::new(),
    };
    let mut defs = Vec::new();
    for (i, o) in objects.iter().enumerate().take(SECTOR_KEYS.len()) {
        let polygon = shape(o, problems);
        check_object(o, Place::Sectors, &[], problems);
        index.add(Place::Sectors, &object_ref(o));
        // An unnamed sector (already reported) gets a stand-in name, so the other checks run.
        let name = if o.name.trim().is_empty() {
            format!("#{}", o.id)
        } else {
            o.name.clone()
        };
        defs.push(SectorDef {
            key: char::from(SECTOR_KEYS[i]).to_string(),
            name,
        });
        for cell in cells_inside(&polygon.unwrap_or_default(), frame.tile, width, height) {
            let at = cell.y as usize * width as usize + cell.x as usize;
            match coverage.owner[at] {
                Some(first) => {
                    coverage
                        .overlaps
                        .entry((first, i))
                        .and_modify(|(n, _)| *n += 1)
                        .or_insert((1, (cell.x, cell.y)));
                }
                None => coverage.owner[at] = Some(i),
            }
        }
    }

    if report_coverage(&coverage, &objects, width, problems) {
        let (key, name) = NO_SECTOR;
        defs.push(SectorDef {
            key: key.into(),
            name: name.into(),
        });
    }
    let grid = coverage
        .owner
        .chunks(width as usize)
        .map(|row| {
            row.iter()
                .map(|o| o.map_or('?', |i| char::from(SECTOR_KEYS[i])))
                .collect()
        })
        .collect();
    SectorLayer {
        defs,
        grid,
        ok: layer.is_some() && problems.len() == before,
    }
}

/// A sector object's outline in px, or `None` (reported) if it isn't a usable shape.
fn shape(o: &Object, problems: &mut Vec<ImportProblem>) -> Option<Vec<Px>> {
    let mut problem = |message: String| {
        problems.push(ImportProblem::object(
            Place::Sectors,
            object_ref(o),
            message,
        ));
    };
    if !o.class().is_empty() && o.class() != "sector" {
        problem(format!("has type \"{}\"; sectors have no type", o.class()));
    }
    if o.rotation != 0.0 {
        problem(format!(
            "is rotated by {}°; sectors can't be rotated",
            o.rotation
        ));
        return None;
    }
    match o.shape() {
        Shape::Polygon(points) => Some(
            points
                .iter()
                .map(|p| Px {
                    x: o.x + p.x,
                    y: o.y + p.y,
                })
                .collect(),
        ),
        Shape::Rectangle if o.width > 0.0 && o.height > 0.0 => {
            Some(rectangle(o.x, o.y, o.width, o.height).to_vec())
        }
        Shape::Rectangle => {
            problem("has no size".into());
            None
        }
        Shape::Point => {
            problem("is a point; sectors are polygons or rectangles".into());
            None
        }
        Shape::Other(what) => {
            problem(format!("is {what}; sectors are polygons or rectangles"));
            None
        }
    }
}

/// Reports overlaps (per pair of sectors) and gaps. Returns whether there are gaps.
fn report_coverage(
    coverage: &Coverage,
    objects: &[&Object],
    width: u32,
    problems: &mut Vec<ImportProblem>,
) -> bool {
    for (&(a, b), &(count, (x, y))) in &coverage.overlaps {
        let cells = if count == 1 {
            format!("1 cell, at tile ({x}, {y})")
        } else {
            format!("{count} cells, first at tile ({x}, {y})")
        };
        problems.push(ImportProblem {
            place: Place::Sectors,
            objects: vec![object_ref(objects[a]), object_ref(objects[b])],
            message: format!("overlap in {cells}"),
        });
    }
    let Some(first) = coverage.owner.iter().position(Option::is_none) else {
        return false;
    };
    let gaps = coverage.owner.iter().filter(|o| o.is_none()).count();
    let (x, y) = (first % width as usize, first / width as usize);
    let message = if gaps == 1 {
        format!("tile ({x}, {y}) is in no sector")
    } else {
        format!("{gaps} cells are in no sector, first at tile ({x}, {y})")
    };
    problems.push(ImportProblem::at(Place::Sectors, message));
    true
}
