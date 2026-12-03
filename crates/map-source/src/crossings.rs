//! Bridges where a road crosses water: the compiler walks each road's line over the painted
//! grid, and a run of water cells under it is a crossing. Each crossing gets an axis-aligned
//! bridge (the simulation keeps cell rectangles): along the road's main direction, as wide
//! as the road, as long as the water in each of its rows, then grown until both short ends
//! are land, as `sim::map` checks them. A ford needs no bridge, and a crossing a hand-drawn
//! bridge already covers is left alone.

use sim::core::grid::{Cell, Grid};
use sim::map::Terrain;

use crate::Frame;
use crate::curve::flatten;
use crate::ground::road_line;
use crate::problem::{FeatureRef, Place, Problem, meters};
use crate::source::{MapSource, Point, Rect, Road};
use crate::style::MapStyle;

/// The longest bridge the compiler builds, m.
const MAX_LENGTH: f64 = 200.0;
/// A crossing more than this far off the grid's axes gets a warning, degrees.
const MAX_SKEW: f64 = 30.0;
/// Samples per cell along a road's line.
const SAMPLES_PER_CELL: f64 = 4.0;

/// A bridge the compiler built for a road: the road's id, which crossing along it (from 1),
/// its rectangle in meters, its name and hp.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct DerivedBridge {
    pub road: String,
    pub n: u32,
    pub rect: Rect,
    pub name: String,
    pub hp: f64,
}

/// A run of water cells under a road's line.
struct Crossing {
    /// The line's samples over the water.
    samples: Vec<Point>,
    cells: Vec<Cell>,
    /// The road's direction across it, m.
    direction: Point,
}

/// The cells of a rectangle, inclusive.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
}

impl Span {
    fn overlaps(self, o: Span) -> bool {
        self.x0 <= o.x1 && o.x0 <= self.x1 && self.y0 <= o.y1 && o.y0 <= self.y1
    }

    fn grown(self, by: u32) -> Span {
        Span {
            x0: self.x0.saturating_sub(by),
            y0: self.y0.saturating_sub(by),
            x1: self.x1 + by,
            y1: self.y1 + by,
        }
    }

    fn contains(self, c: Cell) -> bool {
        (self.x0..=self.x1).contains(&c.x) && (self.y0..=self.y1).contains(&c.y)
    }

    fn rect(self, cell: f64) -> Rect {
        [
            f64::from(self.x0) * cell,
            f64::from(self.y0) * cell,
            f64::from(self.x1 - self.x0 + 1) * cell,
            f64::from(self.y1 - self.y0 + 1) * cell,
        ]
    }
}

/// The cells under a rectangle in meters (rounded to the grid), if it has any.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn span_of(rect: Rect, frame: &Frame) -> Option<Span> {
    let [left, top, width, height] = rect;
    let cell = frame.cell;
    let x0 = (left / cell).round().max(0.0);
    let y0 = (top / cell).round().max(0.0);
    let x1 = ((left + width) / cell).round() - 1.0;
    let y1 = ((top + height) / cell).round() - 1.0;
    (x1 >= x0 && y1 >= y0).then(|| Span {
        x0: x0 as u32,
        y0: y0 as u32,
        x1: (x1 as u32).min(frame.width - 1),
        y1: (y1 as u32).min(frame.height - 1),
    })
}

/// The bridges every road's crossings get, in road order, with their names checked.
pub fn bridges(
    source: &MapSource,
    style: &MapStyle,
    frame: &Frame,
    terrain: &Grid<Terrain>,
    problems: &mut Vec<Problem>,
) -> Vec<DerivedBridge> {
    let hand: Vec<Span> = source
        .bridges
        .iter()
        .filter_map(|b| span_of(b.rect, frame))
        .collect();
    let blocked = blocked(source, frame);
    let mut out: Vec<(DerivedBridge, Span)> = Vec::new();
    for road in &source.roads {
        let me = FeatureRef::new(&road.id, &road.name);
        let mut n = 0;
        for crossing in crossings(road, style, frame, terrain) {
            if crossing
                .cells
                .iter()
                .any(|&c| hand.iter().any(|&h| h.grown(1).contains(c)))
            {
                continue;
            }
            let middle = middle(&crossing.samples);
            let Some(span) = fit(
                &crossing,
                road_width(road, style),
                style,
                frame,
                terrain,
                &blocked,
            ) else {
                problems.push(
                    Problem::error(
                        Place::Roads,
                        format!("crosses water at {} where no bridge fits", meters(middle)),
                    )
                    .about(me.clone())
                    .at(middle),
                );
                continue;
            };
            if hand
                .iter()
                .chain(out.iter().map(|(_, s)| s))
                .any(|&o| o.overlaps(span))
            {
                continue;
            }
            let skew = skew(crossing.direction);
            if skew > MAX_SKEW {
                problems.push(
                    Problem::warning(
                        Place::Roads,
                        format!(
                            "crosses water at {} {skew:.0}° off the grid; cross straighter or draw the bridge",
                            meters(middle)
                        ),
                    )
                    .about(me.clone())
                    .at(middle),
                );
            }
            n += 1;
            let given = road.bridges.get(n as usize - 1);
            out.push((
                DerivedBridge {
                    road: road.id.clone(),
                    n,
                    rect: span.rect(frame.cell),
                    name: given.map_or_else(String::new, |b| b.name.clone()),
                    hp: given
                        .and_then(|b| b.hp)
                        .unwrap_or(style.destructibles.bridge_hp),
                },
                span,
            ));
        }
        if road.bridges.len() > n as usize {
            problems.push(
                Problem::warning(
                    Place::Roads,
                    format!(
                        "names {} bridges but crosses water {}",
                        road.bridges.len(),
                        times(n)
                    ),
                )
                .about(me),
            );
        }
    }
    let mut bridges: Vec<DerivedBridge> = out.into_iter().map(|(b, _)| b).collect();
    name(&mut bridges, source, problems);
    bridges
}

/// `once`, `twice`, `3 times`.
fn times(n: u32) -> String {
    match n {
        0 => "nowhere".to_owned(),
        1 => "once".to_owned(),
        2 => "twice".to_owned(),
        n => format!("{n} times"),
    }
}

/// Fills in the names left out (`Main road bridge`, `Main road bridge 2`; `Bridge 1` for an
/// unnamed road) and reports a name another bridge or building has.
fn name(bridges: &mut [DerivedBridge], source: &MapSource, problems: &mut Vec<Problem>) {
    let mut taken: Vec<String> = source
        .bridges
        .iter()
        .map(|b| b.name.clone())
        .chain(source.buildings.iter().map(|b| b.name.clone()))
        .chain(bridges.iter().map(|b| b.name.clone()))
        .filter(|n| !n.trim().is_empty())
        .collect();
    let mut unnamed = 0;
    for b in bridges.iter_mut() {
        if !b.name.trim().is_empty() {
            continue;
        }
        let road = source
            .roads
            .iter()
            .find(|r| r.id == b.road)
            .map_or("", |r| r.name.as_str());
        let name = if road.is_empty() {
            loop {
                unnamed += 1;
                let candidate = format!("Bridge {unnamed}");
                if !taken.contains(&candidate) {
                    break candidate;
                }
            }
        } else {
            let base = format!("{road} bridge");
            let mut k = 1;
            let mut candidate = base.clone();
            while taken.contains(&candidate) {
                k += 1;
                candidate = format!("{base} {k}");
            }
            candidate
        };
        taken.push(name.clone());
        b.name = name;
    }
    // A name given in the source that's used twice.
    for (i, b) in bridges.iter().enumerate() {
        let twice = source.bridges.iter().any(|o| o.name == b.name)
            || source.buildings.iter().any(|o| o.name == b.name)
            || bridges[..i].iter().any(|o| o.name == b.name);
        if twice {
            let road = source.roads.iter().find(|r| r.id == b.road);
            let me = road.map_or_else(
                || FeatureRef::new(&b.road, ""),
                |r| FeatureRef::new(&r.id, &r.name),
            );
            problems.push(
                Problem::error(
                    Place::Roads,
                    format!(
                        "bridge {} \"{}\": another bridge or building has this name",
                        b.n, b.name
                    ),
                )
                .about(me),
            );
        }
    }
}

/// The cells buildings stand on.
fn blocked(source: &MapSource, frame: &Frame) -> Grid<bool> {
    let mut grid = Grid::new(frame.width, frame.height, frame.cell_f32(), false);
    for b in &source.buildings {
        if let Some(s) = span_of(b.rect, frame) {
            for y in s.y0..=s.y1 {
                for x in s.x0..=s.x1 {
                    *grid.get_mut(Cell { x, y }) = true;
                }
            }
        }
    }
    grid
}

fn road_width(road: &Road, style: &MapStyle) -> f64 {
    style.roads.classes.get(&road.class).map_or(0.0, |class| {
        style.roads.width(class, road.lanes, road.width)
    })
}

/// The runs of water under a road that makes ground (a look-only path crosses nothing).
fn crossings(
    road: &Road,
    style: &MapStyle,
    frame: &Frame,
    terrain: &Grid<Terrain>,
) -> Vec<Crossing> {
    let Some(class) = style.roads.classes.get(&road.class) else {
        return Vec::new();
    };
    let width = road_width(road, style);
    if class.terrain.is_none()
        || road.points.len() < 2
        || road.lanes == Some(0)
        || width.is_nan()
        || width <= 0.0
    {
        return Vec::new();
    }
    let line = road_line(&flatten(road.path(), false), frame);
    let samples = samples(&line, frame.cell / SAMPLES_PER_CELL);
    let wet = |p: Point| cell_of(p, frame).is_some_and(|c| *terrain.get(c) == Terrain::Water);
    let mut out = Vec::new();
    let mut i = 0;
    while i < samples.len() {
        if !wet(samples[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < samples.len() && wet(samples[i]) {
            i += 1;
        }
        let run = &samples[start..i];
        let before = samples[start.saturating_sub(1)];
        let after = samples[i.min(samples.len() - 1)];
        let mut cells: Vec<Cell> = run.iter().filter_map(|&p| cell_of(p, frame)).collect();
        cells.dedup();
        out.push(Crossing {
            samples: run.to_vec(),
            cells,
            direction: [after[0] - before[0], after[1] - before[1]],
        });
    }
    out
}

/// Points along a line, `step` apart, the ends included.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn samples(line: &[Point], step: f64) -> Vec<Point> {
    let mut out = Vec::new();
    for s in line.windows(2) {
        let (a, b) = (s[0], s[1]);
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        let n = (length / step).ceil().max(1.0) as usize;
        for k in 0..n {
            #[allow(clippy::cast_precision_loss)] // a few thousand samples
            let t = k as f64 / n as f64;
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    if let Some(&last) = line.last() {
        out.push(last);
    }
    out
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn cell_of(p: Point, frame: &Frame) -> Option<Cell> {
    let (x, y) = ((p[0] / frame.cell).floor(), (p[1] / frame.cell).floor());
    (x >= 0.0 && y >= 0.0 && x < f64::from(frame.width) && y < f64::from(frame.height)).then_some(
        Cell {
            x: x as u32,
            y: y as u32,
        },
    )
}

/// The mean of the points.
fn mean(points: &[Point]) -> Point {
    #[allow(clippy::cast_precision_loss)] // a few hundred samples
    let n = points.len().max(1) as f64;
    let (x, y) = points
        .iter()
        .fold((0.0, 0.0), |(x, y), p| (x + p[0], y + p[1]));
    [x / n, y / n]
}

/// Where a crossing is, to the meter, for its problems.
fn middle(points: &[Point]) -> Point {
    let [x, y] = mean(points);
    [x.round(), y.round()]
}

/// How far a direction is off the nearer axis, degrees.
fn skew(d: Point) -> f64 {
    let (major, minor) = (d[0].abs().max(d[1].abs()), d[0].abs().min(d[1].abs()));
    if major == 0.0 {
        return 0.0;
    }
    libm::atan2(minor, major).to_degrees()
}

/// The bridge over one crossing, in cells, or `None` when none fits within the map and
/// `MAX_LENGTH`.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn fit(
    crossing: &Crossing,
    road_width: f64,
    style: &MapStyle,
    frame: &Frame,
    terrain: &Grid<Terrain>,
    blocked: &Grid<bool>,
) -> Option<Span> {
    let cell = frame.cell;
    let along_x = crossing.direction[0].abs() >= crossing.direction[1].abs();
    // (along, across) of a cell, and back.
    let (along_n, across_n) = if along_x {
        (frame.width, frame.height)
    } else {
        (frame.height, frame.width)
    };
    let at = |along: u32, across: u32| {
        if along_x {
            Cell {
                x: along,
                y: across,
            }
        } else {
            Cell {
                x: across,
                y: along,
            }
        }
    };
    let wide = |m: f64| (m / cell - 1e-9).ceil().max(1.0) as u32;
    let k = wide(road_width).max(wide(style.destructibles.min_side));
    if k > across_n {
        return None;
    }
    let centre = mean(&crossing.samples)[usize::from(along_x)] / cell;
    let first = ((centre - f64::from(k) / 2.0).round().max(0.0) as u32).min(across_n - k);
    let band = first..first + k;
    let along = |c: &Cell| if along_x { c.x } else { c.y };
    let mut lo = crossing.cells.iter().map(along).min()?;
    let mut hi = crossing.cells.iter().map(along).max()?;
    let max_cells = (MAX_LENGTH / cell).floor() as u32;
    let water = |a: u32| {
        band.clone()
            .any(|b| *terrain.get(at(a, b)) == Terrain::Water)
    };
    let land = |a: u32| {
        band.clone().all(|b| {
            let c = at(a, b);
            *terrain.get(c) != Terrain::Water && !*blocked.get(c)
        })
    };
    // The union of each row's water.
    loop {
        let mut grew = false;
        if lo > 0 && water(lo - 1) {
            lo -= 1;
            grew = true;
        }
        if hi + 1 < along_n && water(hi + 1) {
            hi += 1;
            grew = true;
        }
        if !grew {
            break;
        }
        if hi - lo + 1 > max_cells {
            return None;
        }
    }
    // Longer than wide, so its ends are its short sides.
    let mut west = true;
    while hi - lo < k {
        if west && lo > 0 {
            lo -= 1;
        } else if hi + 1 < along_n {
            hi += 1;
        } else if lo > 0 {
            lo -= 1;
        } else {
            return None;
        }
        west = !west;
    }
    // Both short ends on land.
    if lo == 0 || hi + 1 >= along_n || !land(lo - 1) || !land(hi + 1) || hi - lo + 1 > max_cells {
        return None;
    }
    let (a, b) = (at(lo, first), at(hi, first + k - 1));
    Some(Span {
        x0: a.x,
        y0: a.y,
        x1: b.x,
        y1: b.y,
    })
}

/// The bridge to draw by hand where `road` crosses water nearest `at` (m): the rectangle the
/// compiler would build there, or why there's none.
pub fn propose(
    source: &MapSource,
    style: &MapStyle,
    frame: &Frame,
    terrain: &Grid<Terrain>,
    at: Point,
) -> Result<Rect, String> {
    let reach = |road: &Road| road_width(road, style) / 2.0 + 2.0 * frame.cell;
    let blocked = blocked(source, frame);
    let mut best: Option<(f64, &Road, Crossing)> = None;
    for road in &source.roads {
        for c in crossings(road, style, frame, terrain) {
            let d = c
                .samples
                .iter()
                .map(|p| (p[0] - at[0]).hypot(p[1] - at[1]))
                .fold(f64::INFINITY, f64::min);
            if d <= reach(road) && best.as_ref().is_none_or(|(b, _, _)| d < *b) {
                best = Some((d, road, c));
            }
        }
    }
    let Some((_, road, crossing)) = best else {
        return Err("Click a road where it crosses water".to_owned());
    };
    fit(
        &crossing,
        road_width(road, style),
        style,
        frame,
        terrain,
        &blocked,
    )
    .map(|s| s.rect(frame.cell))
    .ok_or_else(|| format!("No land on both sides within {MAX_LENGTH} m"))
}
