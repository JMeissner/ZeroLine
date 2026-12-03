//! Every feature of the source, list by list: what it is, where, and how big.

use std::fmt::Write;

use map_source::crossings::DerivedBridge;
use map_source::curve::flatten;
use map_source::source::{MapSource, Point, Rect};
use map_source::style::MapStyle;
use sim::map::{DestructibleDef, Map, MapDef};

use super::{at, m, sector_of, who};

pub fn write(
    out: &mut String,
    s: &MapSource,
    style: &MapStyle,
    def: &MapDef,
    derived: &[DerivedBridge],
    map: Option<&Map>,
) {
    shapes(out, s, style);
    placed(out, s, def, derived, map);
}

/// Areas, hills, lines and roads.
fn shapes(out: &mut String, s: &MapSource, style: &MapStyle) {
    heading(out, "areas", s.areas.len());
    for a in &s.areas {
        let ring = flatten(a.path(), true);
        let _ = writeln!(
            out,
            "  {} {}: {}",
            who(&a.id, &a.name),
            a.kind,
            shape(&ring)
        );
    }
    heading(out, "hills", s.hills.len());
    for h in &s.hills {
        let ring = flatten(h.path(), true);
        let _ = writeln!(
            out,
            "  {} {} m high: {}",
            who(&h.id, &h.name),
            m(h.height),
            shape(&ring)
        );
    }
    heading(out, "lines", s.lines.len());
    for l in &s.lines {
        let line = flatten(l.path(), false);
        let _ = writeln!(
            out,
            "  {} {} {} m wide: {}",
            who(&l.id, &l.name),
            l.kind,
            m(l.width),
            course(&line)
        );
    }
    heading(out, "roads", s.roads.len());
    for r in &s.roads {
        let line = flatten(r.path(), false);
        let width = style.roads.classes.get(&r.class).map_or_else(
            || "?".to_owned(),
            |c| m(style.roads.width(c, r.lanes, r.width)),
        );
        let _ = writeln!(
            out,
            "  {} {} {width} m: {}",
            who(&r.id, &r.name),
            r.class,
            course(&line)
        );
    }
}

/// Buildings, bridges, sectors, points, approaches and labels.
fn placed(
    out: &mut String,
    s: &MapSource,
    def: &MapDef,
    derived: &[DerivedBridge],
    map: Option<&Map>,
) {
    // `, in Old town` when the map loaded.
    let inside =
        |p: Point| map.map_or_else(String::new, |map| format!(", in {}", sector_of(map, p)));
    heading(out, "buildings", s.buildings.len());
    for b in &s.buildings {
        let stats = match built(def, &b.name) {
            Some(DestructibleDef::Building { hp, capacity, .. }) => {
                format!(", hp {}, holds {capacity}", m(f64::from(*hp)))
            }
            _ => String::new(),
        };
        let _ = writeln!(
            out,
            "  {} {}{stats}{}",
            who(&b.id, &b.name),
            rect(b.rect),
            inside(middle(b.rect))
        );
    }
    // A bridge's place among the destructibles is how command logs name it.
    let number = |name: &str| {
        def.destructibles
            .iter()
            .position(|d| d.name() == name)
            .map_or_else(String::new, |i| format!(", destructible {i}"))
    };
    let spans = |r: Rect| {
        map.map_or_else(String::new, |map| {
            let [a, z] = ends(r);
            format!(", from {} to {}", sector_of(map, a), sector_of(map, z))
        })
    };
    heading(out, "bridges", s.bridges.len() + derived.len());
    for b in &s.bridges {
        let hp = built(def, &b.name)
            .map_or_else(String::new, |d| format!(", hp {}", m(f64::from(d.hp()))));
        let _ = writeln!(
            out,
            "  {} {}{hp}{}{}",
            who(&b.id, &b.name),
            rect(b.rect),
            spans(b.rect),
            number(&b.name)
        );
    }
    for b in derived {
        let _ = writeln!(
            out,
            "  \"{}\" {}, hp {}{}{}, built where road {} crosses water (crossing {})",
            b.name,
            rect(b.rect),
            m(b.hp),
            spans(b.rect),
            number(&b.name),
            b.road,
            b.n
        );
    }
    heading(out, "sectors", s.sectors.len());
    for sector in &s.sectors {
        let ring = flatten(sector.path(), true);
        let _ = writeln!(out, "  {}: {}", who(&sector.id, &sector.name), shape(&ring));
    }
    heading(out, "points", s.points.len());
    for p in &s.points {
        let kind = format!("{:?}", p.kind).to_lowercase();
        let _ = writeln!(
            out,
            "  {} {kind} \"{}\" at {}{}",
            p.id,
            p.name,
            at(p.at),
            inside(p.at)
        );
    }
    heading(out, "approaches", s.approaches.len());
    for a in &s.approaches {
        let line = flatten(a.path(), false);
        let _ = writeln!(out, "  {} from \"{}\": {}", a.id, a.entry, course(&line));
    }
    heading(out, "labels", s.labels.len());
    for l in &s.labels {
        let _ = writeln!(out, "  {} {} \"{}\" at {}", l.id, l.kind, l.text, at(l.at));
    }
}

/// `areas (12)`, after a blank line; nothing for an empty list.
fn heading(out: &mut String, list: &str, n: usize) {
    if n > 0 {
        let _ = write!(out, "\n{list} ({n})\n");
    }
}

/// The destructible the compiler made from the feature named `name`.
fn built<'a>(def: &'a MapDef, name: &str) -> Option<&'a DestructibleDef> {
    def.destructibles.iter().find(|d| d.name() == name)
}

/// `x 50–72, y 32–44 (22 × 12 m), 264 m²` for an outline.
fn shape(ring: &[Point]) -> String {
    format!("{}, {} m²", bounds(ring), m(area(ring).round()))
}

/// `from (0, 22) to (80, 24), 81 m` for a line.
fn course(line: &[Point]) -> String {
    match (line.first(), line.last()) {
        (Some(&a), Some(&b)) => {
            format!("from {} to {}, {} m", at(a), at(b), m(length(line).round()))
        }
        _ => "no points".to_owned(),
    }
}

/// `[62, 34, 8 × 6 m]`.
fn rect(r: Rect) -> String {
    format!("[{}, {}, {} × {} m]", m(r[0]), m(r[1]), m(r[2]), m(r[3]))
}

/// Just past each short end of a bridge's rectangle.
fn ends(r: Rect) -> [Point; 2] {
    let [left, top, width, height] = r;
    if width >= height {
        let y = top + height / 2.0;
        [[left - 1.0, y], [left + width + 1.0, y]]
    } else {
        let x = left + width / 2.0;
        [[x, top - 1.0], [x, top + height + 1.0]]
    }
}

fn middle(r: Rect) -> Point {
    [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0]
}

/// `x 50–72, y 32–44 (22 × 12 m)`.
fn bounds(points: &[Point]) -> String {
    let Some(&first) = points.first() else {
        return "no points".to_owned();
    };
    let (mut lo, mut hi) = (first, first);
    for p in points {
        lo = [lo[0].min(p[0]), lo[1].min(p[1])];
        hi = [hi[0].max(p[0]), hi[1].max(p[1])];
    }
    format!(
        "x {}–{}, y {}–{} ({} × {} m)",
        m(lo[0]),
        m(hi[0]),
        m(lo[1]),
        m(hi[1]),
        m(hi[0] - lo[0]),
        m(hi[1] - lo[1])
    )
}

/// The area inside a ring (shoelace).
fn area(ring: &[Point]) -> f64 {
    let n = ring.len();
    let twice: f64 = (0..n)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    twice.abs() / 2.0
}

fn length(line: &[Point]) -> f64 {
    line.windows(2)
        .map(|s| (s[1][0] - s[0][0]).hypot(s[1][1] - s[0][1]))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn area_and_bounds_of_a_square() {
        let square = [[0.0, 0.0], [10.0, 0.0], [10.0, 4.0], [0.0, 4.0]];
        assert!((area(&square) - 40.0).abs() < 1e-9);
        assert_eq!(bounds(&square), "x 0–10, y 0–4 (10 × 4 m)");
        assert!((length(&square) - 24.0).abs() < 1e-9);
    }
}
