//! The optional `roads` layer (plan M11.2, Decision 5): polylines of class `road`, each with
//! a `width` in meters. Each becomes a `RoadDef` (its points in meters), and every cell whose
//! center lies within `width / 2` of the line becomes road, over open ground, forest and
//! hill. Water and fords stay: a road meets a river at a bridge, which is a destructible on
//! top. Tiled's polylines are straight segments, so a bend is more points.

use sim::core::math::vec2;
use sim::map::RoadDef;

use super::objects::{ENTRY_STEP, check_names, check_object, object_ref, property, sorted};
use super::{Frame, SYMBOLS};
use crate::import_map::report::{ImportProblem, ObjectIndex, Place};
use crate::import_map::tiled::{Layer, Object, Shape};

pub fn roads(
    layer: Option<&Layer>,
    frame: &Frame,
    index: &mut ObjectIndex,
    problems: &mut Vec<ImportProblem>,
) -> Vec<RoadDef> {
    let objects = sorted(layer);
    check_names(&objects, Place::Roads, problems);
    let mut roads = Vec::new();
    for o in objects {
        if let Some(road) = road(o, frame, problems) {
            index.add(Place::Roads, &object_ref(o));
            roads.push(road);
        }
    }
    roads
}

fn road(o: &Object, frame: &Frame, problems: &mut Vec<ImportProblem>) -> Option<RoadDef> {
    let mut usable = check_object(o, Place::Roads, &["width"], problems);
    let mut problem = |message: String| {
        problems.push(ImportProblem::object(Place::Roads, object_ref(o), message));
    };
    match o.class() {
        "road" => {}
        "" => problem("has no type; set its class to road".into()),
        other => problem(format!("unknown type \"{other}\"; roads are of type road")),
    }
    let Some(points) = &o.polyline else {
        let shape = match o.shape() {
            Shape::Rectangle => "a rectangle",
            Shape::Polygon(_) => "a polygon",
            Shape::Point => "a point",
            Shape::Other(what) => what,
        };
        problem(format!("is {shape}; roads are polylines"));
        return None;
    };
    if o.rotation != 0.0 {
        problem(format!(
            "is rotated by {}°; roads can't be rotated",
            o.rotation
        ));
        usable = false;
    }
    if points.len() < 2 {
        problem(format!(
            "has {} points; a road needs two or more",
            points.len()
        ));
        usable = false;
    }
    let width = match property(o, "width").map(super::objects::number) {
        Some(Some(w)) if w > 0.0 => w,
        Some(Some(w)) => {
            problem(format!("\"width\" must be more than 0 m, got {w}"));
            usable = false;
            0.0
        }
        Some(None) => {
            problem("\"width\" must be a number (meters)".into());
            usable = false;
            0.0
        }
        None => {
            problem("has no \"width\" property; add a float property (meters)".into());
            usable = false;
            0.0
        }
    };
    let meters = |px: f64| {
        let m = px / frame.tile * f64::from(frame.cell_size);
        (m / ENTRY_STEP).round() * ENTRY_STEP
    };
    let (east, south) = (
        f64::from(frame.width) * f64::from(frame.cell_size),
        f64::from(frame.height) * f64::from(frame.cell_size),
    );
    let mut at = Vec::with_capacity(points.len());
    for p in points {
        let (x, y) = (meters(o.x + p.x), meters(o.y + p.y));
        if !(0.0..=east).contains(&x) || !(0.0..=south).contains(&y) {
            problem(format!("point ({x}, {y}) m is outside the map"));
            usable = false;
        }
        #[allow(clippy::cast_possible_truncation)] // positions are a few hundred meters
        at.push(vec2(x as f32, y as f32));
    }
    #[allow(clippy::cast_possible_truncation)] // a width is a few meters
    let width = width as f32;
    usable.then(|| RoadDef {
        name: o.name.clone(),
        width,
        points: at,
    })
}

/// Paints road over every cell whose center lies within `width / 2` of a road's line,
/// except water and fords.
pub fn paint(terrain: &mut [String], roads: &[RoadDef], cell_size: f32) {
    let symbol = |t: sim::map::Terrain| {
        SYMBOLS
            .iter()
            .find(|(k, _)| *k == t)
            .map(|&(_, s)| s)
            .expect("every terrain has a symbol")
    };
    let (road, water, ford) = (
        symbol(sim::map::Terrain::Road),
        symbol(sim::map::Terrain::Water),
        symbol(sim::map::Terrain::Ford),
    );
    let size = f64::from(cell_size);
    for (row_y, line) in terrain.iter_mut().enumerate() {
        let mut row: Vec<char> = line.chars().collect();
        for (x, c) in row.iter_mut().enumerate() {
            if *c == water || *c == ford || *c == road {
                continue;
            }
            #[allow(clippy::cast_precision_loss)] // map sides are at most 1,024 cells
            let center = ((x as f64 + 0.5) * size, (row_y as f64 + 0.5) * size);
            if roads.iter().any(|r| covers(r, center)) {
                *c = road;
            }
        }
        *line = row.into_iter().collect();
    }
}

/// Whether `p` (m) lies within `width / 2` of the road's line.
pub fn covers(road: &RoadDef, p: (f64, f64)) -> bool {
    let half = f64::from(road.width) / 2.0;
    road.points.windows(2).any(|s| {
        let (a, b) = (
            (f64::from(s[0].x), f64::from(s[0].y)),
            (f64::from(s[1].x), f64::from(s[1].y)),
        );
        distance(p, a, b) <= half
    })
}

/// The distance from `p` to the segment `a`–`b`.
fn distance(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx * dx + dy * dy;
    let t = if length == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length).clamp(0.0, 1.0)
    };
    let (cx, cy) = (a.0 + t * dx, a.1 + t * dy);
    ((p.0 - cx).powi(2) + (p.1 - cy).powi(2)).sqrt()
}
