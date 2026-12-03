//! The terrain grid, painted from the source: areas in list order (a later one wins), then
//! hills, lines and roads, each over the terrains its style rule lets it replace, and the
//! size checks of these features.

use sim::core::grid::{Cell, Grid};
use sim::map::Terrain;

use crate::Frame;
use crate::curve::flatten;
use crate::problem::{FeatureRef, Place, Problem, center, meters};
use crate::raster::{cells_inside, cells_near};
use crate::source::{MapSource, Path, Point};
use crate::style::{GroundRule, MapStyle};
use crate::thin::{cells_wide, thin_cells};

/// A road's points are rounded to this many meters, which is exact in binary, so the line
/// the drawing strokes is the one its cells were painted under.
const ROAD_STEP: f64 = 0.125;

pub fn paint(
    source: &MapSource,
    style: &MapStyle,
    frame: &Frame,
    problems: &mut Vec<Problem>,
) -> Grid<Terrain> {
    let mut terrain = Grid::new(frame.width, frame.height, frame.cell_f32(), Terrain::Open);
    areas(source, style, frame, &mut terrain, problems);
    hills(source, style, frame, &mut terrain, problems);
    lines(source, style, frame, &mut terrain, problems);
    roads(source, style, frame, &mut terrain, problems);
    terrain
}

fn areas(
    source: &MapSource,
    style: &MapStyle,
    frame: &Frame,
    terrain: &mut Grid<Terrain>,
    problems: &mut Vec<Problem>,
) {
    let k = cells_wide(style.min_width.area, frame.cell);
    for a in &source.areas {
        let me = FeatureRef::new(&a.id, &a.name);
        let Some(kind) = style.areas.get(&a.kind) else {
            problems.push(
                Problem::error(
                    Place::Areas,
                    format!(
                        "unknown kind \"{}\"; use {}",
                        a.kind,
                        keys(style.areas.keys())
                    ),
                )
                .about(me),
            );
            continue;
        };
        let Some(cells) = ring_cells(a.path(), frame, Place::Areas, &me, problems) else {
            continue;
        };
        thin(
            &cells,
            k,
            style.min_width.area,
            frame,
            Place::Areas,
            &me,
            problems,
        );
        for c in cells {
            *terrain.get_mut(c) = kind.terrain;
        }
    }
}

fn hills(
    source: &MapSource,
    style: &MapStyle,
    frame: &Frame,
    terrain: &mut Grid<Terrain>,
    problems: &mut Vec<Problem>,
) {
    let k = cells_wide(style.min_width.hill, frame.cell);
    for h in &source.hills {
        let me = FeatureRef::new(&h.id, &h.name);
        if h.height.is_nan() || h.height <= 0.0 {
            problems.push(
                Problem::error(Place::Hills, "height must be more than 0 m").about(me.clone()),
            );
        }
        let Some(cells) = ring_cells(h.path(), frame, Place::Hills, &me, problems) else {
            continue;
        };
        thin(
            &cells,
            k,
            style.min_width.hill,
            frame,
            Place::Hills,
            &me,
            problems,
        );
        stamp(terrain, &cells, &style.hills);
    }
}

fn lines(
    source: &MapSource,
    style: &MapStyle,
    frame: &Frame,
    terrain: &mut Grid<Terrain>,
    problems: &mut Vec<Problem>,
) {
    for l in &source.lines {
        let me = FeatureRef::new(&l.id, &l.name);
        let Some(kind) = style.lines.get(&l.kind) else {
            problems.push(
                Problem::error(
                    Place::Lines,
                    format!(
                        "unknown kind \"{}\"; use {}",
                        l.kind,
                        keys(style.lines.keys())
                    ),
                )
                .about(me),
            );
            continue;
        };
        if l.width.is_nan() || l.width <= 0.0 {
            problems.push(Problem::error(Place::Lines, "width must be more than 0 m").about(me));
            continue;
        }
        if l.width < kind.min_width {
            problems.push(
                Problem::warning(
                    Place::Lines,
                    format!(
                        "is {} m wide; a {} is at least {} m",
                        l.width, l.kind, kind.min_width
                    ),
                )
                .about(me.clone()),
            );
        }
        let Some(line) = line_points(l.path(), Place::Lines, &me, problems) else {
            continue;
        };
        let cells = cells_near(&line, l.width / 2.0, frame.cell, frame.width, frame.height);
        stamp(terrain, &cells, &kind.rule());
    }
}

fn roads(
    source: &MapSource,
    style: &MapStyle,
    frame: &Frame,
    terrain: &mut Grid<Terrain>,
    problems: &mut Vec<Problem>,
) {
    for r in &source.roads {
        let me = FeatureRef::new(&r.id, &r.name);
        let Some(class) = style.roads.classes.get(&r.class) else {
            problems.push(
                Problem::error(
                    Place::Roads,
                    format!(
                        "unknown class \"{}\"; use {}",
                        r.class,
                        keys(style.roads.classes.keys())
                    ),
                )
                .about(me),
            );
            continue;
        };
        if r.lanes == Some(0) {
            problems.push(Problem::error(Place::Roads, "has 0 lanes").about(me));
            continue;
        }
        let width = style.roads.width(class, r.lanes, r.width);
        if width.is_nan() || width <= 0.0 {
            problems.push(Problem::error(Place::Roads, "width must be more than 0 m").about(me));
            continue;
        }
        if width < class.min_width {
            problems.push(
                Problem::warning(
                    Place::Roads,
                    format!(
                        "is {width} m wide; a {} road is at least {} m",
                        r.class, class.min_width
                    ),
                )
                .about(me.clone()),
            );
        }
        let Some(line) = line_points(r.path(), Place::Roads, &me, problems) else {
            continue;
        };
        let line = road_line(&line, frame);
        if let Some(t) = class.terrain {
            let rule = GroundRule {
                terrain: t,
                over: style.roads.over.clone(),
            };
            let cells = cells_near(&line, width / 2.0, frame.cell, frame.width, frame.height);
            stamp(terrain, &cells, &rule);
        }
    }
}

/// A road's flattened line as its cells are painted under it and the drawing strokes it:
/// inside the map and rounded.
pub fn road_line(line: &[Point], frame: &Frame) -> Vec<Point> {
    let round = |v: f64| (v / ROAD_STEP).round() * ROAD_STEP;
    let (w, h) = (
        f64::from(frame.width) * frame.cell,
        f64::from(frame.height) * frame.cell,
    );
    line.iter()
        .map(|p| [round(p[0].clamp(0.0, w)), round(p[1].clamp(0.0, h))])
        .collect()
}

/// The cells inside a closed path, or `None` (reported) when it isn't a polygon.
pub fn ring_cells(
    path: Path<'_>,
    frame: &Frame,
    place: Place,
    me: &FeatureRef,
    problems: &mut Vec<Problem>,
) -> Option<Vec<Cell>> {
    if !corners_ok(path, place, me, problems) {
        return None;
    }
    if path.points.len() < 3 {
        problems.push(
            Problem::error(
                place,
                format!(
                    "has {}; a shape needs at least 3",
                    points(path.points.len())
                ),
            )
            .about(me.clone()),
        );
        return None;
    }
    let ring = flatten(path, true);
    let cells = cells_inside(&ring, frame.cell, frame.width, frame.height);
    if cells.is_empty() {
        problems.push(Problem::warning(place, "covers no cell's center").about(me.clone()));
    }
    Some(cells)
}

/// The flattened line of an open path, or `None` (reported) when it has under two points.
pub fn line_points(
    path: Path<'_>,
    place: Place,
    me: &FeatureRef,
    problems: &mut Vec<Problem>,
) -> Option<Vec<Point>> {
    if !corners_ok(path, place, me, problems) {
        return None;
    }
    if path.points.len() < 2 {
        problems.push(
            Problem::error(
                place,
                format!("has {}; a line needs at least 2", points(path.points.len())),
            )
            .about(me.clone()),
        );
        return None;
    }
    Some(flatten(path, false))
}

fn corners_ok(path: Path<'_>, place: Place, me: &FeatureRef, problems: &mut Vec<Problem>) -> bool {
    match path.corners.iter().find(|&&i| i >= path.points.len()) {
        Some(i) => {
            problems.push(
                Problem::error(
                    place,
                    format!("corner {i} isn't one of its {} points", path.points.len()),
                )
                .about(me.clone()),
            );
            false
        }
        None => true,
    }
}

/// Warns about the cells of a feature that no block `k` cells wide covers, in one problem.
pub fn thin(
    cells: &[Cell],
    k: u32,
    min: f64,
    frame: &Frame,
    place: Place,
    me: &FeatureRef,
    problems: &mut Vec<Problem>,
) {
    let thin = thin_cells(cells, k);
    let Some(&first) = thin.first() else {
        return;
    };
    let at = center(first, frame.cell);
    let cells = if thin.len() == 1 {
        "1 cell".to_owned()
    } else {
        format!("{} cells", thin.len())
    };
    problems.push(
        Problem::warning(
            place,
            format!("narrower than {min} m in {cells}, first at {}", meters(at)),
        )
        .about(me.clone())
        .at(at),
    );
}

/// `1 point`, `2 points`
fn points(n: usize) -> String {
    if n == 1 {
        "1 point".to_owned()
    } else {
        format!("{n} points")
    }
}

fn stamp(terrain: &mut Grid<Terrain>, cells: &[Cell], rule: &GroundRule) {
    for &c in cells {
        let t = terrain.get_mut(c);
        if rule.paints_over(*t) {
            *t = rule.terrain;
        }
    }
}

/// `forest, water or field`
pub fn keys<'a>(keys: impl Iterator<Item = &'a String>) -> String {
    let keys: Vec<&str> = keys.map(String::as_str).collect();
    match keys.split_last() {
        Some((last, [])) => (*last).to_owned(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
        None => String::new(),
    }
}
