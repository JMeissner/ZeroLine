//! The destructibles (grid-snapped rectangles) and spawns (points) layers, and the checks
//! every object layer shares.

use std::collections::BTreeMap;

use serde_json::Value;
use sim::map::{CellArea, DestructibleDef, EntryDef, RallyPointDef, StagingPointDef};

use super::Frame;
use crate::import_map::report::{ImportProblem, ObjectIndex, ObjectRef, Place};
use crate::import_map::tiled::{Layer, Object, Property, Shape};

/// An entry's or rally point's position is rounded to this many meters, which is exact in binary,
/// so it reads back identically everywhere.
pub(super) const ENTRY_STEP: f64 = 0.125;

/// Objects of a layer, in ID order (Tiled keeps them in draw order).
pub(super) fn sorted(layer: Option<&Layer>) -> Vec<&Object> {
    let mut objects: Vec<&Object> = layer.map_or_else(Vec::new, |l| l.objects.iter().collect());
    objects.sort_by_key(|o| o.id);
    objects
}

pub(super) fn object_ref(o: &Object) -> ObjectRef {
    ObjectRef {
        id: o.id,
        name: o.name.clone(),
    }
}

/// Checks shared by every object: no template, a name, no unexpected properties.
/// Returns whether the object is usable.
pub(super) fn check_object(
    o: &Object,
    place: Place,
    allowed: &[&str],
    problems: &mut Vec<ImportProblem>,
) -> bool {
    let mut usable = true;
    let mut problem = |message: String| {
        problems.push(ImportProblem::object(place, object_ref(o), message));
    };
    if o.template.is_some() {
        problem("uses a template; detach it (right-click → Detach)".into());
        usable = false;
    }
    if o.name.trim().is_empty() {
        problem("has no name".into());
        usable = false;
    }
    for p in o
        .properties
        .iter()
        .filter(|p| !allowed.contains(&p.name.as_str()))
    {
        let expected = match allowed {
            [] => "it has no properties".to_owned(),
            [one] => format!("it has only {one}"),
            more => format!("it has {}", more.join(" and ")),
        };
        problem(format!("unknown property \"{}\"; {expected}", p.name));
    }
    usable
}

/// Reports every name used by more than one object of a layer.
pub(super) fn check_names(objects: &[&Object], place: Place, problems: &mut Vec<ImportProblem>) {
    let mut by_name: BTreeMap<&str, Vec<ObjectRef>> = BTreeMap::new();
    for o in objects.iter().filter(|o| !o.name.trim().is_empty()) {
        by_name.entry(&o.name).or_default().push(object_ref(o));
    }
    for (_, refs) in by_name.into_iter().filter(|(_, refs)| refs.len() > 1) {
        problems.push(ImportProblem {
            place,
            objects: refs,
            message: "have the same name".into(),
        });
    }
}

pub fn destructibles(
    layer: Option<&Layer>,
    frame: &Frame,
    index: &mut ObjectIndex,
    problems: &mut Vec<ImportProblem>,
) -> Vec<DestructibleDef> {
    let objects = sorted(layer);
    check_names(&objects, Place::Destructibles, problems);
    let mut defs = Vec::new();
    for o in objects {
        let allowed: &[&str] = match o.class() {
            "bridge" => &["hp"],
            "building" => &["hp", "capacity"],
            other => {
                let message = if other.is_empty() {
                    "has no type; set its class to bridge or building".to_owned()
                } else {
                    format!("unknown type \"{other}\"; use bridge or building")
                };
                problems.push(ImportProblem::object(
                    Place::Destructibles,
                    object_ref(o),
                    message,
                ));
                continue;
            }
        };
        if !check_object(o, Place::Destructibles, allowed, problems) {
            continue;
        }
        let Some(area) = area(o, frame, problems) else {
            continue;
        };
        let mut problem = |message: String| {
            problems.push(ImportProblem::object(
                Place::Destructibles,
                object_ref(o),
                message,
            ));
        };
        // A stand-in hp keeps the object in, so the other checks still see it.
        #[allow(clippy::cast_possible_truncation)] // hp values are small
        let hp = if let Some(p) = property(o, "hp") {
            number(p).map_or_else(
                || {
                    problem("\"hp\" must be a number".into());
                    1.0
                },
                |v| v as f32,
            )
        } else {
            problem("has no \"hp\" property; add a float property".into());
            1.0
        };
        index.add(Place::Destructibles, &object_ref(o));
        let name = o.name.clone();
        if o.class() == "bridge" {
            defs.push(DestructibleDef::Bridge { name, area, hp });
            continue;
        }
        let capacity = if let Some(p) = property(o, "capacity") {
            whole_number(p).unwrap_or_else(|| {
                problem("\"capacity\" must be a whole number".into());
                1
            })
        } else {
            problem("has no \"capacity\" property; add an int property".into());
            1
        };
        defs.push(DestructibleDef::Building {
            name,
            area,
            hp,
            capacity,
        });
    }
    defs
}

/// A destructible's area in cells. It must be an unrotated rectangle on the tile grid.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // checked to be in range
fn area(o: &Object, frame: &Frame, problems: &mut Vec<ImportProblem>) -> Option<CellArea> {
    let mut problem = |message: String| {
        problems.push(ImportProblem::object(
            Place::Destructibles,
            object_ref(o),
            message,
        ));
    };
    match o.shape() {
        Shape::Rectangle if o.width > 0.0 && o.height > 0.0 => {}
        Shape::Rectangle => {
            problem("has no size".into());
            return None;
        }
        Shape::Polygon(_) => {
            problem("is a polygon; destructibles are rectangles".into());
            return None;
        }
        Shape::Point => {
            problem("is a point; destructibles are rectangles".into());
            return None;
        }
        Shape::Other(what) => {
            problem(format!("is {what}; destructibles are rectangles"));
            return None;
        }
    }
    if o.rotation != 0.0 {
        problem(format!(
            "is rotated by {}°; destructibles can't be rotated",
            o.rotation
        ));
    }
    if o.x < 0.0 || o.y < 0.0 {
        problem("lies partly outside the map".into());
        return None;
    }
    let cells = [o.x, o.y, o.width, o.height].map(|px| px / frame.tile);
    if cells.iter().any(|c| (c - c.round()).abs() > 1e-6) {
        problem(format!(
            "is not on the tile grid (x {}, y {}, {} × {} px); turn on View → Snapping → Snap to Grid",
            o.x, o.y, o.width, o.height
        ));
    }
    let [x, y, width, height] = cells.map(|c| c.round().min(f64::from(u32::MAX)) as u32);
    Some(CellArea {
        x,
        y,
        width,
        height,
    })
}

/// The spawns layer: entries, rally points and staging points.
pub struct Spawns {
    pub entries: Vec<EntryDef>,
    pub rally_points: Vec<RallyPointDef>,
    pub staging_points: Vec<StagingPointDef>,
}

/// Points of class `entry` (where attackers enter), `rally` (a sector's rally point) and
/// `staging` (where the attacker gathers before a push out of the sector).
pub fn spawns(
    layer: Option<&Layer>,
    frame: &Frame,
    index: &mut ObjectIndex,
    problems: &mut Vec<ImportProblem>,
) -> Spawns {
    let objects = sorted(layer);
    check_names(&objects, Place::Spawns, problems);
    let mut out = Spawns {
        entries: Vec::new(),
        rally_points: Vec::new(),
        staging_points: Vec::new(),
    };
    for o in objects {
        let mut usable = check_object(o, Place::Spawns, &[], problems);
        let mut problem = |message: String| {
            problems.push(ImportProblem::object(Place::Spawns, object_ref(o), message));
        };
        let class = o.class();
        match class {
            "entry" | "rally" | "staging" => {}
            "" => problem("has no type; set its class to entry, rally or staging".into()),
            other => problem(format!(
                "unknown type \"{other}\"; spawns are of type entry, rally or staging"
            )),
        }
        let what = match class {
            "rally" => "rally points",
            "staging" => "staging points",
            _ => "entries",
        };
        match o.shape() {
            Shape::Point => {}
            Shape::Rectangle => {
                problem(format!("is a rectangle; {what} are points"));
                usable = false;
            }
            Shape::Polygon(_) => {
                problem(format!("is a polygon; {what} are points"));
                usable = false;
            }
            Shape::Other(shape) => {
                problem(format!("is {shape}; {what} are points"));
                usable = false;
            }
        }
        if !usable {
            continue;
        }
        index.add(Place::Spawns, &object_ref(o));
        let meters = |px: f64| {
            let m = px / frame.tile * f64::from(frame.cell_size);
            #[allow(clippy::cast_possible_truncation)] // positions are a few hundred meters
            let rounded = ((m / ENTRY_STEP).round() * ENTRY_STEP) as f32;
            rounded
        };
        let at = sim::core::math::vec2(meters(o.x), meters(o.y));
        let name = o.name.clone();
        match class {
            "rally" => out.rally_points.push(RallyPointDef { name, at }),
            "staging" => out.staging_points.push(StagingPointDef { name, at }),
            _ => out.entries.push(EntryDef { name, at }),
        }
    }
    out
}

pub(super) fn property<'a>(o: &'a Object, name: &str) -> Option<&'a Property> {
    o.properties.iter().find(|p| p.name == name)
}

/// A numeric property's value (`int` or `float` in Tiled).
pub(super) fn number(p: &Property) -> Option<f64> {
    match (p.kind.as_str(), &p.value) {
        ("int" | "float", Value::Number(n)) => n.as_f64(),
        _ => None,
    }
}

fn whole_number(p: &Property) -> Option<u32> {
    match (p.kind.as_str(), &p.value) {
        ("int", Value::Number(n)) => n.as_u64().and_then(|v| u32::try_from(v).ok()),
        _ => None,
    }
}
