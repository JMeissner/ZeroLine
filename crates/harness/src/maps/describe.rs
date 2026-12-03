//! `harness map describe`: a map source in words, for reading instead of looking: every
//! feature with its bounds and size, each sector's terrain and neighbours, how the roads
//! connect, where the water can be crossed, and how far each sector is on foot from each
//! entry. The grid parts need a map without errors; the feature list is always there.

mod crossings;
mod features;
mod ground;

use std::fmt::Write;
use std::path::PathBuf;

use clap::Args;
use map_source::Compiled;
use map_source::source::{MapSource, Point};
use map_source::style::MapStyle;
use sim::core::math::vec2;
use sim::map::Map;

use super::{compile, display, load_style};

#[derive(Args)]
pub struct DescribeArgs {
    /// A .map.json file.
    path: PathBuf,
    #[arg(long, default_value = "content/map-style.json")]
    style: PathBuf,
}

pub fn run(args: &DescribeArgs) -> bool {
    let Some(style) = load_style(&args.style) else {
        return false;
    };
    let Some((source, compiled)) = compile(&args.path, &style) else {
        return false;
    };
    print!(
        "{}",
        describe(&display(&args.path), &source, &compiled, &style)
    );
    true
}

/// The whole description.
pub fn describe(file: &str, source: &MapSource, compiled: &Compiled, style: &MapStyle) -> String {
    let def = &compiled.def;
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{}: {} × {} m ({} × {} cells of {} m), elevation {} m",
        source.name,
        m(source.size.width),
        m(source.size.height),
        def.width,
        def.height,
        m(source.cell_size),
        m(source.elevation)
    );
    let errors = compiled.errors();
    let warnings = compiled.problems.len() - errors;
    if errors + warnings > 0 {
        let _ = writeln!(
            out,
            "{errors} errors, {warnings} warnings: harness map check {file}"
        );
    }
    let map = if errors == 0 {
        Map::load(def).ok()
    } else {
        None
    };
    features::write(
        &mut out,
        source,
        style,
        def,
        &compiled.bridges,
        map.as_ref(),
    );
    crossings::write(&mut out, source, style, def);
    match &map {
        Some(map) => ground::write(&mut out, map, def),
        None => out.push_str("\n(no sector terrain, borders or distances: the map has errors)\n"),
    }
    out
}

/// Meters to one decimal, without a trailing `.0`.
fn m(v: f64) -> String {
    format!("{}", (v * 10.0).round() / 10.0)
}

/// `(12, 7.5)`.
fn at(p: Point) -> String {
    format!("({}, {})", m(p[0]), m(p[1]))
}

/// The sector a point lies in.
#[allow(clippy::cast_possible_truncation)] // map coordinates are small
fn sector_of(map: &Map, p: Point) -> &str {
    let id = map.sectors.sector_at(vec2(p[0] as f32, p[1] as f32));
    &map.sectors.get(id).name
}

/// `a7 "Mill woods"`, or `a7` without a name.
fn who(id: &str, name: &str) -> String {
    if name.is_empty() {
        id.to_owned()
    } else {
        format!("{id} \"{name}\"")
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn small() -> String {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let style = load_style(&root.join("content/map-style.json")).unwrap();
        let (source, compiled) = compile(
            &root.join("crates/map-source/tests/maps/small.map.json"),
            &style,
        )
        .unwrap();
        describe("small.map.json", &source, &compiled, &style)
    }

    #[test]
    fn describes_the_small_map() {
        let text = small();
        let expect = [
            "Small: 80 × 48 m (40 × 24 cells of 2 m), elevation 100 m",
            "  a2 \"Barley\" field: x 50–72, y 32–44 (22 × 12 m), 264 m²",
            "  b2 \"Barn\" [62, 34, 8 × 6 m], hp 300, holds 6, in East",
            "  x1 \"Bridge\" [32, 20, 18 × 6 m], hp 300, from West to East",
            "  p1 entry \"East road\" at (78, 24), in East",
            "  l1 \"Little river\" (river): bridges Bridge",
            "  West: East 24",
            "  Main road: over Bridge; leaves the map at (0, 22), (80, 24)",
        ];
        for line in expect {
            assert!(text.contains(line), "missing {line:?} in:\n{text}");
        }
        assert!(text.contains("from East road: "), "{text}");
    }
}
