//! The map's look as a display list (`content/maps/<name>.drawing.json`): fills, strokes and
//! text in meters, in drawing order, with their colours resolved from the style. The game,
//! the editor and the SVG writer only paint it; every decision about the look is made here.

mod labels;

use serde::{Deserialize, Serialize};

use crate::Frame;
use crate::contours::{contours, level_text};
use crate::crossings::DerivedBridge;
use crate::curve::flatten;
use crate::ground::road_line;
use crate::polyline::round;
use crate::problem::{FeatureRef, Place, Problem};
use crate::source::{MapSource, Point, Rect};
use crate::style::{Edge, Halo, MapStyle, StructurePaint};
use labels::Labels;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Drawing {
    /// Meters.
    pub width: f64,
    pub height: f64,
    /// The colour of open ground, under everything.
    pub background: String,
    /// Areas, lines, contours and roads: under the units.
    pub ground: Vec<Figure>,
    /// Buildings and bridges as they stand intact. The game draws its own, which change in
    /// play; the SVG and the editor use these.
    pub structures: Vec<Figure>,
    /// Text, over everything.
    pub labels: Vec<Figure>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Figure {
    Fill {
        points: Vec<Point>,
        color: String,
        alpha: f64,
    },
    Stroke {
        points: Vec<Point>,
        /// Joins the last point back to the first.
        closed: bool,
        /// Meters.
        width: f64,
        color: String,
        alpha: f64,
        /// Meters on, meters off, …; empty for a solid line (round caps), dashed lines have
        /// square-cut dashes.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        dash: Vec<f64>,
    },
    Text {
        text: String,
        /// The middle of the text, in meters.
        at: Point,
        /// Degrees, clockwise.
        angle: f64,
        /// Meters.
        size: f64,
        color: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        halo: Option<Halo>,
    },
}

fn rounded(points: &[Point]) -> Vec<Point> {
    let mut out: Vec<Point> = points.iter().copied().map(round).collect();
    out.dedup();
    out
}

fn edge(points: Vec<Point>, closed: bool, e: &Edge) -> Figure {
    Figure::Stroke {
        points,
        closed,
        width: e.width,
        color: e.color.clone(),
        alpha: e.alpha,
        dash: e.dash.clone(),
    }
}

/// The look of `source`. Features the compiler rejects (unknown kinds, too few points) are
/// left out; they're already reported. Labels of an unknown kind are reported here.
#[allow(clippy::too_many_lines)] // one pass per kind of feature, in drawing order
pub fn draw(
    source: &MapSource,
    style: &MapStyle,
    frame: &Frame,
    derived: &[DerivedBridge],
    problems: &mut Vec<Problem>,
) -> Drawing {
    let size = [
        f64::from(frame.width) * frame.cell,
        f64::from(frame.height) * frame.cell,
    ];
    let mut ground = Vec::new();
    // What gets written along lines, once the ground is drawn: (text, line, ring).
    let mut water: Vec<(String, Vec<Point>, bool)> = Vec::new();
    let mut heights: Vec<(String, Vec<Point>, bool)> = Vec::new();
    let mut names: Vec<(String, Vec<Point>, bool)> = Vec::new();

    for a in &source.areas {
        let Some(kind) = style.areas.get(&a.kind) else {
            continue;
        };
        if a.points.len() < 3 {
            continue;
        }
        let ring = rounded(&flatten(a.path(), true));
        if let Some(e) = &kind.edge {
            ground.push(fill(ring.clone(), &kind.fill, kind.alpha));
            ground.push(edge(ring, true, e));
        } else {
            ground.push(fill(ring, &kind.fill, kind.alpha));
        }
    }
    for l in &source.lines {
        let Some(kind) = style.lines.get(&l.kind) else {
            continue;
        };
        if l.points.len() < 2 || l.width.is_nan() || l.width <= 0.0 {
            continue;
        }
        let line = rounded(&flatten(l.path(), false));
        if !l.name.is_empty() {
            water.push((l.name.clone(), line.clone(), false));
        }
        ground.push(stroke(line, false, l.width, &kind.color, kind.alpha, &[]));
    }
    for c in contours(source, &style.contours, size) {
        let s = &style.contours;
        let width = if c.index { s.index_width } else { s.width };
        if c.index {
            heights.push((level_text(c.level), c.points.clone(), c.closed));
        }
        ground.push(stroke(c.points, c.closed, width, &s.color, s.alpha, &[]));
    }
    for class_name in &style.roads.draw_order {
        let Some(class) = style.roads.classes.get(class_name) else {
            continue;
        };
        for r in source.roads.iter().filter(|r| &r.class == class_name) {
            let width = style.roads.width(class, r.lanes, r.width);
            if r.points.len() < 2 || r.lanes == Some(0) || width.is_nan() || width <= 0.0 {
                continue;
            }
            let line = road_line(&flatten(r.path(), false), frame);
            if !r.name.is_empty() {
                names.push((r.name.clone(), line.clone(), false));
            }
            ground.push(stroke(line, false, width, &class.color, 1.0, &class.dash));
        }
    }

    let mut structures = Vec::new();
    for b in &source.buildings {
        structure(&mut structures, b.rect, &style.buildings);
    }
    for b in &source.bridges {
        structure(&mut structures, b.rect, &style.bridges);
    }
    for b in derived {
        structure(&mut structures, b.rect, &style.bridges);
    }

    // Text by priority: the map's own labels where they're put, then road names, water
    // names and the heights of the contours wherever they still fit.
    let mut labels = Labels::default();
    for l in &source.labels {
        let Some(kind) = style.labels.get(&l.kind) else {
            problems.push(
                Problem::error(
                    Place::Labels,
                    format!(
                        "unknown kind \"{}\"; use {}",
                        l.kind,
                        crate::ground::keys(style.labels.keys())
                    ),
                )
                .about(FeatureRef::new(&l.id, "")),
            );
            continue;
        };
        labels.put(&l.text, round(l.at), l.angle, kind);
    }
    for (kind, list) in [("road", &names), ("water", &water), ("contour", &heights)] {
        for (text, line, closed) in list {
            labels.along(text, line, *closed, &style.labels[kind]);
        }
    }

    Drawing {
        width: size[0],
        height: size[1],
        background: style.background.clone(),
        ground,
        structures,
        labels: labels.into_figures(),
    }
}

fn fill(points: Vec<Point>, color: &str, alpha: f64) -> Figure {
    Figure::Fill {
        points,
        color: color.to_owned(),
        alpha,
    }
}

fn stroke(
    points: Vec<Point>,
    closed: bool,
    width: f64,
    color: &str,
    alpha: f64,
    dash: &[f64],
) -> Figure {
    Figure::Stroke {
        points,
        closed,
        width,
        color: color.to_owned(),
        alpha,
        dash: dash.to_vec(),
    }
}

/// A building's or bridge's rectangle (only unturned ones exist so far).
fn structure(out: &mut Vec<Figure>, rect: Rect, paint: &StructurePaint) {
    let [x, y, w, h] = rect;
    let corners = rounded(&[[x, y], [x + w, y], [x + w, y + h], [x, y + h]]);
    out.push(fill(corners.clone(), &paint.fill, paint.alpha));
    out.push(edge(corners, true, &paint.edge));
}

#[cfg(test)]
#[allow(clippy::float_cmp)] // coordinates rounded to exact steps
mod tests {
    use serde_json::json;

    use super::*;
    use crate::style::shipped;

    fn drawing(extra: &serde_json::Value) -> (Drawing, Vec<Problem>) {
        let mut s = json!({ "format": 1, "name": "T", "cellSize": 2, "size": { "width": 200, "height": 100 } });
        for (k, v) in extra.as_object().unwrap() {
            s[k] = v.clone();
        }
        let source: MapSource = serde_json::from_value(s).unwrap();
        let frame = Frame {
            width: 100,
            height: 50,
            cell: 2.0,
        };
        let mut problems = Vec::new();
        (
            draw(&source, &shipped(), &frame, &[], &mut problems),
            problems,
        )
    }

    fn texts(figures: &[Figure]) -> Vec<&str> {
        figures
            .iter()
            .filter_map(|f| match f {
                Figure::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn areas_are_drawn_in_list_order_with_their_kinds_colour() {
        let (d, _) = drawing(&json!({ "areas": [
            { "id": "a1", "kind": "forest", "points": [[0, 0], [50, 0], [50, 50]] },
            { "id": "a2", "kind": "water", "points": [[10, 0], [40, 0], [40, 30]] }
        ]}));
        let colors: Vec<&str> = d
            .ground
            .iter()
            .map(|f| match f {
                Figure::Fill { color, .. } => color.as_str(),
                _ => "",
            })
            .collect();
        assert_eq!(colors, ["#c0d897", "#94c1e1"]);
        assert_eq!(d.background, "#e8e5d8");
    }

    #[test]
    fn major_roads_are_drawn_over_minor_ones_and_named_roads_are_labelled() {
        let (d, _) = drawing(&json!({ "roads": [
            { "id": "r1", "name": "Main road", "class": "primary", "points": [[0, 50], [200, 50]] },
            { "id": "r2", "class": "path", "points": [[100, 0], [100, 100]] }
        ]}));
        let widths: Vec<f64> = d
            .ground
            .iter()
            .filter_map(|f| match f {
                Figure::Stroke { width, .. } => Some(*width),
                _ => None,
            })
            .collect();
        assert_eq!(
            widths,
            [1.5, 6.0],
            "the path first, the primary road over it"
        );
        assert_eq!(texts(&d.labels), ["MAIN ROAD"]);
    }

    #[test]
    fn buildings_and_bridges_are_structures() {
        let (d, _) = drawing(&json!({
            "buildings": [{ "id": "b1", "name": "Inn", "rect": [10, 10, 8, 6] }],
            "bridges": [{ "id": "x1", "name": "B", "rect": [40, 10, 16, 6] }]
        }));
        assert_eq!(d.structures.len(), 4, "a fill and an edge each");
        assert!(
            matches!(&d.structures[0], Figure::Fill { points, .. } if points[2] == [18.0, 16.0])
        );
    }

    #[test]
    fn hills_become_labelled_contours_and_labels_need_a_known_kind() {
        let (d, problems) = drawing(&json!({
            "elevation": 100,
            "hills": [{ "id": "h1", "height": 10, "smooth": true,
                        "points": [[40, 10], [160, 10], [160, 90], [40, 90]] }],
            "labels": [
                { "id": "t1", "kind": "place", "text": "Hof", "at": [20, 20] },
                { "id": "t2", "kind": "graffiti", "text": "x", "at": [20, 20] }
            ]
        }));
        let contour_lines = d
            .ground
            .iter()
            .filter(|f| matches!(f, Figure::Stroke { .. }))
            .count();
        assert_eq!(contour_lines, 3, "102.5, 105 and 107.5 m");
        let labels = texts(&d.labels);
        assert!(labels.contains(&"105"), "{labels:?}");
        assert!(labels.contains(&"Hof"), "{labels:?}");
        assert_eq!(problems.len(), 1);
        assert!(
            problems[0]
                .to_string()
                .contains("unknown kind \"graffiti\""),
            "{}",
            problems[0]
        );
    }
}
