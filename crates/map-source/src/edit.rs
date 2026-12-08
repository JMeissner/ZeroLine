//! Edits of a whole source that the editor and `harness map` share: resizing the map.
//!
//! `resize` grows (positive) or crops (negative) each edge by whole cells. Every feature
//! moves by `(left, top)`. Growing, the sector corners on an old edge move out to the new
//! one, so the new strip joins the sector already there; entries at an edge that moves move
//! with it, so attackers still enter at the edge. Cropping, areas, hills and sectors are clipped to the new rectangle (a convex
//! clip, so the sectors still cover every cell once); points, labels, buildings and bridges
//! left wholly outside are removed and reported. Roads and lines are left as they are: the
//! compiler keeps a road's line on the map already.

use serde::{Deserialize, Serialize};

use crate::source::{MapSource, Point, Rect};

/// Meters to add at each edge; negative crops.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Edges {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// What a resize changed beyond moving things.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct ResizeReport {
    /// `buildings › "Inn" (b3)`: features left wholly outside.
    pub removed: Vec<String>,
    /// Areas, hills and sectors cut at the new edge.
    pub clipped: Vec<String>,
}

/// The fewest cells a side.
pub const MIN_CELLS: f64 = 3.0;
/// Within this of an old edge, a sector corner is on it (m).
const ON_EDGE: f64 = 0.25;

/// The resized source and what it lost, or why it can't be resized.
pub fn resize(source: &MapSource, edges: Edges) -> Result<(MapSource, ResizeReport), String> {
    let r = Resizing::new(source, edges)?;
    let mut s = source.clone();
    let mut report = ResizeReport::default();
    s.size.width = r.width;
    s.size.height = r.height;
    r.rings(&mut s.areas, "areas", false, &mut report);
    r.rings(&mut s.hills, "hills", false, &mut report);
    r.rings(&mut s.sectors, "sectors", true, &mut report);
    for l in &mut s.lines {
        l.points = l.points.iter().map(|&p| r.shift(p)).collect();
    }
    for road in &mut s.roads {
        road.points = road.points.iter().map(|&p| r.shift(p)).collect();
    }
    for a in &mut s.approaches {
        a.points = a.points.iter().map(|&p| r.shift(p)).collect();
    }
    s.points = std::mem::take(&mut s.points)
        .into_iter()
        .filter_map(|mut p| {
            p.at = r.shift(p.at);
            if matches!(
                p.kind,
                crate::source::PointKind::Entry | crate::source::PointKind::AirEntry
            ) {
                p.at = r.entry(p.at);
            }
            r.keep(p.at, &mut report, || {
                format!("points › {}", who(&p.id, &p.name))
            })
            .then_some(p)
        })
        .collect();
    s.labels = std::mem::take(&mut s.labels)
        .into_iter()
        .filter_map(|mut l| {
            l.at = r.shift(l.at);
            r.keep(l.at, &mut report, || format!("labels › {}", who(&l.id, "")))
                .then_some(l)
        })
        .collect();
    s.buildings = std::mem::take(&mut s.buildings)
        .into_iter()
        .filter_map(|mut b| {
            b.rect = r.moved(b.rect);
            r.keep_rect(b.rect, &mut report, || {
                format!("buildings › {}", who(&b.id, &b.name))
            })
            .then_some(b)
        })
        .collect();
    s.bridges = std::mem::take(&mut s.bridges)
        .into_iter()
        .filter_map(|mut b| {
            b.rect = r.moved(b.rect);
            r.keep_rect(b.rect, &mut report, || {
                format!("bridges › {}", who(&b.id, &b.name))
            })
            .then_some(b)
        })
        .collect();
    Ok((s, report))
}

/// A resize under way: the edges, the new size, and where the old edges lie now.
struct Resizing {
    edges: Edges,
    cell: f64,
    width: f64,
    height: f64,
    west: f64,
    north: f64,
    east: f64,
    south: f64,
}

impl Resizing {
    fn new(source: &MapSource, edges: Edges) -> Result<Resizing, String> {
        let cell = source.cell_size;
        for (name, v) in [
            ("left", edges.left),
            ("top", edges.top),
            ("right", edges.right),
            ("bottom", edges.bottom),
        ] {
            if !v.is_finite() || ((v / cell).round() * cell - v).abs() > 1e-9 {
                return Err(format!(
                    "{name} is {v} m; it must be a whole number of {cell} m cells"
                ));
            }
        }
        let (old_width, old_height) = (source.size.width, source.size.height);
        let width = old_width + edges.left + edges.right;
        let height = old_height + edges.top + edges.bottom;
        let max = f64::from(sim::map::MAX_SIDE) * cell;
        for (name, v) in [("width", width), ("height", height)] {
            if v < MIN_CELLS * cell || v > max {
                return Err(format!(
                    "the new {name} would be {v} m; it must be between {} and {max} m",
                    MIN_CELLS * cell
                ));
            }
        }
        Ok(Resizing {
            edges,
            cell,
            width,
            height,
            west: edges.left,
            north: edges.top,
            east: edges.left + old_width,
            south: edges.top + old_height,
        })
    }

    fn shift(&self, p: Point) -> Point {
        [p[0] + self.edges.left, p[1] + self.edges.top]
    }

    fn moved(&self, r: Rect) -> Rect {
        [r[0] + self.edges.left, r[1] + self.edges.top, r[2], r[3]]
    }

    fn inside(&self, p: Point) -> bool {
        p[0] >= 0.0 && p[1] >= 0.0 && p[0] <= self.width && p[1] <= self.height
    }

    /// Whether a point stays; one that doesn't is reported.
    fn keep(&self, p: Point, report: &mut ResizeReport, who: impl FnOnce() -> String) -> bool {
        let inside = self.inside(p);
        if !inside {
            report.removed.push(who());
        }
        inside
    }

    /// Whether a rectangle stays (some of it on the map); one that doesn't is reported.
    fn keep_rect(&self, r: Rect, report: &mut ResizeReport, who: impl FnOnce() -> String) -> bool {
        let outside =
            r[0] + r[2] <= 0.0 || r[1] + r[3] <= 0.0 || r[0] >= self.width || r[1] >= self.height;
        if outside {
            report.removed.push(who());
        }
        !outside
    }

    /// A sector corner on a grown edge, moved out to the new edge.
    fn to_edge(&self, p: Point) -> Point {
        let e = &self.edges;
        let mut q = p;
        if e.left > 0.0 && (q[0] - self.west).abs() <= ON_EDGE {
            q[0] = 0.0;
        }
        if e.right > 0.0 && (q[0] - self.east).abs() <= ON_EDGE {
            q[0] = self.width;
        }
        if e.top > 0.0 && (q[1] - self.north).abs() <= ON_EDGE {
            q[1] = 0.0;
        }
        if e.bottom > 0.0 && (q[1] - self.south).abs() <= ON_EDGE {
            q[1] = self.height;
        }
        q
    }

    /// An entry within a cell of an edge that moves stays as close to the new one.
    fn entry(&self, mut at: Point) -> Point {
        let e = &self.edges;
        if e.left != 0.0 && at[0] - self.west <= self.cell {
            at[0] -= e.left;
        }
        if e.right != 0.0 && self.east - at[0] <= self.cell {
            at[0] += e.right;
        }
        if e.top != 0.0 && at[1] - self.north <= self.cell {
            at[1] -= e.top;
        }
        if e.bottom != 0.0 && self.south - at[1] <= self.cell {
            at[1] += e.bottom;
        }
        at
    }

    /// Areas, hills or sectors moved, sectors' corners on a grown edge moved out to it, and
    /// any left partly outside clipped (or removed when nothing's left).
    fn rings<F: Ring>(
        &self,
        list: &mut Vec<F>,
        place: &str,
        snap: bool,
        report: &mut ResizeReport,
    ) {
        let frame = [0.0, 0.0, self.width, self.height];
        let mut kept = Vec::new();
        for mut f in std::mem::take(list) {
            let points: Vec<Point> = f
                .points()
                .iter()
                .map(|&p| self.shift(p))
                .map(|p| if snap { self.to_edge(p) } else { p })
                .collect();
            if points.iter().all(|&p| self.inside(p)) {
                f.set_points(points, false);
                kept.push(f);
                continue;
            }
            let clipped = clip(&points, frame);
            let who = format!("{place} › {}", who(f.id(), f.name()));
            if clipped.len() < 3 {
                report.removed.push(who);
                continue;
            }
            report.clipped.push(who);
            f.set_points(clipped, true);
            kept.push(f);
        }
        *list = kept;
    }
}

/// A feature drawn as a ring: an area, a hill or a sector.
trait Ring {
    fn id(&self) -> &str;
    fn name(&self) -> &str;
    fn points(&self) -> &[Point];
    /// New points; `clipped` drops the sharp corners (their indices no longer hold).
    fn set_points(&mut self, points: Vec<Point>, clipped: bool);
}

macro_rules! ring {
    ($($t:ty),*) => {$(
        impl Ring for $t {
            fn id(&self) -> &str {
                &self.id
            }
            fn name(&self) -> &str {
                &self.name
            }
            fn points(&self) -> &[Point] {
                &self.points
            }
            fn set_points(&mut self, points: Vec<Point>, clipped: bool) {
                self.points = points;
                if clipped {
                    self.corners.clear();
                }
            }
        }
    )*};
}
ring!(
    crate::source::Area,
    crate::source::Hill,
    crate::source::Sector
);

fn who(id: &str, name: &str) -> String {
    if name.is_empty() {
        format!("({id})")
    } else {
        format!("\"{name}\" ({id})")
    }
}

/// A ring clipped to the rectangle `[x0, y0, x1, y1]` (Sutherland–Hodgman), its corners
/// rounded to the format's half meter.
fn clip(ring: &[Point], [x0, y0, x1, y1]: [f64; 4]) -> Vec<Point> {
    type Inside = fn(Point, f64) -> bool;
    let edges: [(Inside, usize, f64); 4] = [
        (|p, v| p[0] >= v, 0, x0),
        (|p, v| p[0] <= v, 0, x1),
        (|p, v| p[1] >= v, 1, y0),
        (|p, v| p[1] <= v, 1, y1),
    ];
    let mut out: Vec<Point> = ring.to_vec();
    for (keep, axis, v) in edges {
        let input = std::mem::take(&mut out);
        let Some(&last) = input.last() else {
            break;
        };
        let mut prev = last;
        for &p in &input {
            let cross = |a: Point, b: Point| {
                let t = (v - a[axis]) / (b[axis] - a[axis]);
                let mut q = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                q[axis] = v;
                q
            };
            match (keep(p, v), keep(prev, v)) {
                (true, true) => out.push(p),
                (true, false) => {
                    out.push(cross(prev, p));
                    out.push(p);
                }
                (false, true) => out.push(cross(prev, p)),
                (false, false) => {}
            }
            prev = p;
        }
    }
    let round = |v: f64| (v * 2.0).round() / 2.0;
    let mut rounded: Vec<Point> = out
        .into_iter()
        .map(|p| [round(p[0]), round(p[1])])
        .collect();
    rounded.dedup();
    if rounded.len() > 1 && rounded.first() == rounded.last() {
        rounded.pop();
    }
    rounded
}

#[cfg(test)]
mod tests;
