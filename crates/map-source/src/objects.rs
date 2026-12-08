//! Buildings and bridges (grid-snapped rectangles → destructibles), points (entries, rally
//! and staging points), approaches and labels, and the id and name checks every list shares.

use std::collections::BTreeMap;

use sim::core::math::vec2;
use sim::map::{AirEntryDef, CellArea, DestructibleDef, EntryDef, RallyPointDef, StagingPointDef};

use crate::Frame;
use crate::crossings::DerivedBridge;
use crate::ground::line_points;
use crate::problem::{FeatureIndex, FeatureRef, Place, Problem, meters};
use crate::source::{MapSource, PointKind, Rect};
use crate::style::MapStyle;

/// A point's position is rounded to this many meters, which is exact in binary, so it
/// reads back identically everywhere.
const POINT_STEP: f64 = 0.125;

/// Every feature's id is unique in the file; reports each id used more than once.
pub fn ids(source: &MapSource, problems: &mut Vec<Problem>) {
    let mut seen: BTreeMap<&str, (Place, &str)> = BTreeMap::new();
    for (place, id, name) in all_features(source) {
        if id.trim().is_empty() {
            problems.push(Problem::error(place, "has no id").about(FeatureRef::new(id, name)));
            continue;
        }
        if let Some((first, _)) = seen.get(id) {
            problems.push(
                Problem::error(
                    place,
                    format!("id \"{id}\" is already used in {}", first.label()),
                )
                .about(FeatureRef::new(id, name)),
            );
        } else {
            seen.insert(id, (place, name));
        }
    }
}

/// (list, id, name) of every feature, in report order.
fn all_features(s: &MapSource) -> Vec<(Place, &str, &str)> {
    let mut all: Vec<(Place, &str, &str)> = Vec::new();
    all.extend(
        s.areas
            .iter()
            .map(|f| (Place::Areas, f.id.as_str(), f.name.as_str())),
    );
    all.extend(
        s.hills
            .iter()
            .map(|f| (Place::Hills, f.id.as_str(), f.name.as_str())),
    );
    all.extend(
        s.lines
            .iter()
            .map(|f| (Place::Lines, f.id.as_str(), f.name.as_str())),
    );
    all.extend(
        s.roads
            .iter()
            .map(|f| (Place::Roads, f.id.as_str(), f.name.as_str())),
    );
    all.extend(
        s.buildings
            .iter()
            .map(|f| (Place::Buildings, f.id.as_str(), f.name.as_str())),
    );
    all.extend(
        s.bridges
            .iter()
            .map(|f| (Place::Bridges, f.id.as_str(), f.name.as_str())),
    );
    all.extend(
        s.sectors
            .iter()
            .map(|f| (Place::Sectors, f.id.as_str(), f.name.as_str())),
    );
    all.extend(
        s.points
            .iter()
            .map(|f| (Place::Points, f.id.as_str(), f.name.as_str())),
    );
    all.extend(
        s.approaches
            .iter()
            .map(|f| (Place::Approaches, f.id.as_str(), "")),
    );
    all.extend(s.labels.iter().map(|f| (Place::Labels, f.id.as_str(), "")));
    all
}

/// Names the game shows or missions use: present, and unique where they must be (sectors;
/// buildings and bridges together; all points; named roads).
pub fn names(source: &MapSource, problems: &mut Vec<Problem>) {
    let sectors = tagged(
        Place::Sectors,
        source.sectors.iter().map(|f| (&f.id, &f.name)),
    );
    let mut destructibles = tagged(
        Place::Buildings,
        source.buildings.iter().map(|f| (&f.id, &f.name)),
    );
    destructibles.extend(tagged(
        Place::Bridges,
        source.bridges.iter().map(|f| (&f.id, &f.name)),
    ));
    let points = tagged(
        Place::Points,
        source.points.iter().map(|f| (&f.id, &f.name)),
    );
    for list in [&sectors, &destructibles, &points] {
        missing_names(list, problems);
        duplicates(list, problems);
    }
    // A road's name is optional (its id stands in), but two roads don't share one.
    let roads = tagged(Place::Roads, source.roads.iter().map(|f| (&f.id, &f.name)));
    duplicates(&roads, problems);
}

/// (list, id, name) of each feature.
fn tagged<'a>(
    place: Place,
    features: impl Iterator<Item = (&'a String, &'a String)>,
) -> Vec<(Place, &'a str, &'a str)> {
    features
        .map(|(id, name)| (place, id.as_str(), name.as_str()))
        .collect()
}

fn missing_names(list: &[(Place, &str, &str)], problems: &mut Vec<Problem>) {
    for &(place, id, name) in list {
        if name.trim().is_empty() {
            problems.push(Problem::error(place, "has no name").about(FeatureRef::new(id, name)));
        }
    }
}

/// One problem per name used more than once, naming every feature that uses it.
fn duplicates(list: &[(Place, &str, &str)], problems: &mut Vec<Problem>) {
    let mut by_name: BTreeMap<&str, Vec<(Place, &str)>> = BTreeMap::new();
    for &(place, id, name) in list {
        if !name.trim().is_empty() {
            by_name.entry(name).or_default().push((place, id));
        }
    }
    for (name, users) in by_name {
        if users.len() > 1 {
            let mut p = Problem::error(users[0].0, "have the same name");
            for (_, id) in users {
                p = p.about(FeatureRef::new(id, name));
            }
            problems.push(p);
        }
    }
}

/// Bridges drawn by hand, the bridges built where roads cross water, then buildings, as the
/// simulation's destructibles: a destructible's id is its place in this list, and command
/// logs name bridges by it.
pub fn destructibles(
    source: &MapSource,
    style: &MapStyle,
    frame: &Frame,
    derived: &[DerivedBridge],
    index: &mut FeatureIndex,
    problems: &mut Vec<Problem>,
) -> Vec<DestructibleDef> {
    let d = &style.destructibles;
    let mut defs = Vec::new();
    for b in &source.bridges {
        let me = FeatureRef::new(&b.id, &b.name);
        index.add(Place::Bridges, me.clone());
        let Some(area) = rectangle(
            b.rect,
            b.angle,
            d.min_side,
            frame,
            Place::Bridges,
            &me,
            problems,
        ) else {
            continue;
        };
        defs.push(DestructibleDef::Bridge {
            name: b.name.clone(),
            area,
            #[allow(clippy::cast_possible_truncation)] // hp is a few hundred
            hp: b.hp.unwrap_or(d.bridge_hp) as f32,
        });
    }
    for b in derived {
        if let Some(road) = source.roads.iter().find(|r| r.id == b.road) {
            index.add_derived(&b.name, FeatureRef::new(&road.id, &road.name));
        }
        let Some(area) = rectangle(
            b.rect,
            0.0,
            d.min_side,
            frame,
            Place::Roads,
            &FeatureRef::new(&b.road, &b.name),
            problems,
        ) else {
            continue;
        };
        defs.push(DestructibleDef::Bridge {
            name: b.name.clone(),
            area,
            #[allow(clippy::cast_possible_truncation)] // hp is a few hundred
            hp: b.hp as f32,
        });
    }
    for b in &source.buildings {
        let me = FeatureRef::new(&b.id, &b.name);
        index.add(Place::Buildings, me.clone());
        let Some(area) = rectangle(
            b.rect,
            b.angle,
            d.min_side,
            frame,
            Place::Buildings,
            &me,
            problems,
        ) else {
            continue;
        };
        let square_meters = b.rect[2] * b.rect[3];
        defs.push(DestructibleDef::Building {
            name: b.name.clone(),
            area,
            #[allow(clippy::cast_possible_truncation)] // hp is a few hundred
            hp: b.hp.unwrap_or_else(|| d.building_hp(square_meters)) as f32,
            capacity: b.capacity.unwrap_or_else(|| d.capacity(square_meters)),
        });
    }
    defs
}

/// A rectangle in meters as cells, or `None` (reported) when it's turned, off the grid or
/// too small.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn rectangle(
    rect: Rect,
    angle: f64,
    min_side: f64,
    frame: &Frame,
    place: Place,
    me: &FeatureRef,
    problems: &mut Vec<Problem>,
) -> Option<CellArea> {
    let mut problem =
        |message: String| problems.push(Problem::error(place, message).about(me.clone()));
    let [x, y, w, h] = rect;
    if angle != 0.0 {
        problem(format!(
            "is turned by {angle}°; buildings and bridges can't be turned yet"
        ));
        return None;
    }
    let on_grid = |v: f64| v >= 0.0 && ((v / frame.cell).round() * frame.cell - v).abs() < 1e-9;
    if ![x, y, w, h].into_iter().all(on_grid) {
        problem(format!(
            "rect [{x}, {y}, {w}, {h}] isn't on the {} m grid; snap every value to a multiple of it",
            frame.cell
        ));
        return None;
    }
    if w.min(h) < min_side {
        problem(format!(
            "is {w} × {h} m; its shorter side must be at least {min_side} m"
        ));
        return None;
    }
    let cells = |v: f64| (v / frame.cell).round() as u32;
    Some(CellArea {
        x: cells(x),
        y: cells(y),
        width: cells(w),
        height: cells(h),
    })
}

/// Entries, rally and staging points, as the simulation keeps them.
#[derive(Default)]
pub struct Markers {
    pub entries: Vec<EntryDef>,
    pub rally_points: Vec<RallyPointDef>,
    pub staging_points: Vec<StagingPointDef>,
    pub air_entries: Vec<AirEntryDef>,
}

pub fn points(source: &MapSource, index: &mut FeatureIndex) -> Markers {
    let mut out = Markers::default();
    for p in &source.points {
        index.add(Place::Points, FeatureRef::new(&p.id, &p.name));
        #[allow(clippy::cast_possible_truncation)] // positions are a few hundred meters
        let round = |v: f64| ((v / POINT_STEP).round() * POINT_STEP) as f32;
        let at = vec2(round(p.at[0]), round(p.at[1]));
        let name = p.name.clone();
        match p.kind {
            PointKind::Entry => out.entries.push(EntryDef { name, at }),
            PointKind::Rally => out.rally_points.push(RallyPointDef { name, at }),
            PointKind::Staging => out.staging_points.push(StagingPointDef { name, at }),
            PointKind::AirEntry => out.air_entries.push(AirEntryDef { name, at }),
        }
    }
    out
}

/// Each approach starts from an entry that exists and has a line to follow.
pub fn approaches(source: &MapSource, problems: &mut Vec<Problem>) {
    for a in &source.approaches {
        let me = FeatureRef::new(&a.id, "");
        let entry = source
            .points
            .iter()
            .any(|p| p.kind == PointKind::Entry && p.name == a.entry);
        if !entry {
            problems.push(
                Problem::error(
                    Place::Approaches,
                    format!("entry \"{}\" isn't an entry point", a.entry),
                )
                .about(me.clone()),
            );
        }
        line_points(a.path(), Place::Approaches, &me, problems);
    }
}

/// Labels have text and lie on the map.
pub fn labels(source: &MapSource, frame: &Frame, problems: &mut Vec<Problem>) {
    for l in &source.labels {
        let me = FeatureRef::new(&l.id, "");
        if l.text.trim().is_empty() {
            problems.push(Problem::error(Place::Labels, "has no text").about(me.clone()));
        }
        if !frame.contains(l.at) {
            problems.push(
                Problem::warning(
                    Place::Labels,
                    format!("is at {}, off the map", meters(l.at)),
                )
                .about(me),
            );
        }
    }
}
