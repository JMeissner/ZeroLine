//! Compiler tests: golden fixtures, and one test per rule with the source built in the test.
//!
//! To update the golden files after an intended change: `BLESS=1 cargo test -p map-source`.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use sim::map::{DestructibleDef, Terrain};

use super::*;
use crate::raster::cells_near;
use crate::style::shipped;

mod crossings;
mod lint;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/maps")
        .join(name)
}

/// Compares `actual` with the golden file `name`, or rewrites it when `BLESS` is set.
#[track_caller]
fn assert_golden(name: &str, actual: &str) {
    let path = fixture(name);
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap();
    assert!(
        expected == actual,
        "{name} differs (run with BLESS=1 to update):\n--- expected\n{expected}\n--- actual\n{actual}"
    );
}

fn compile_file(name: &str) -> Compiled {
    let text = std::fs::read_to_string(fixture(name)).unwrap();
    let source = parse(&text).unwrap_or_else(|p| panic!("{p}"));
    compile(&source, &shipped()).unwrap_or_else(|p| panic!("{}", report(name, &p)))
}

/// A source with an 8 × 6 cell map (16 × 12 m) and one sector, plus `extra` fields.
fn source(extra: &Value) -> MapSource {
    let mut s = json!({
        "format": 1, "name": "T", "cellSize": 2, "size": { "width": 16, "height": 12 },
        "sectors": [{ "id": "s1", "name": "All", "points": [[0, 0], [16, 0], [16, 12], [0, 12]] }],
        "points": [
            { "id": "p1", "kind": "entry", "name": "E", "at": [15, 1] },
            { "id": "p2", "kind": "rally", "name": "R", "at": [1, 1] }
        ]
    });
    for (k, v) in extra.as_object().unwrap() {
        s[k] = v.clone();
    }
    parse(&s.to_string()).unwrap_or_else(|p| panic!("{p}"))
}

fn compiled(extra: &Value) -> Compiled {
    compile(&source(extra), &shipped()).unwrap_or_else(|p| panic!("{}", report("test", &p)))
}

/// The lines the drawing strokes on the ground, with their widths.
fn strokes(c: &Compiled) -> Vec<(&[[f64; 2]], f64)> {
    c.drawing
        .ground
        .iter()
        .filter_map(|f| match f {
            drawing::Figure::Stroke { points, width, .. } => Some((points.as_slice(), *width)),
            _ => None,
        })
        .collect()
}

fn messages(c: &Compiled) -> Vec<String> {
    c.problems.iter().map(ToString::to_string).collect()
}

/// The terrain symbol of `(x, y)`.
fn at(c: &Compiled, x: usize, y: usize) -> char {
    c.def.terrain[y].chars().nth(x).unwrap()
}

#[test]
fn the_small_fixture_compiles_to_its_golden_json() {
    let c = compile_file("small.map.json");
    // A map this small has gameplay warnings (an entry next to a rally point), no errors.
    assert_eq!(c.errors(), 0, "{}", report("small.map.json", &c.problems));
    assert_golden("small.json", &to_json(&c.def));
}

#[test]
fn the_small_fixture_draws_to_its_golden_drawing() {
    let c = compile_file("small.map.json");
    let mut pretty = serde_json::to_string_pretty(&c.drawing).unwrap();
    pretty.push('\n');
    assert_golden("small.drawing.json", &pretty);
}

#[test]
fn the_broken_fixture_reports_every_problem() {
    let c = compile_file("broken.map.json");
    assert_golden(
        "broken.txt",
        &report("crates/map-source/tests/maps/broken.map.json", &c.problems),
    );
}

#[test]
fn compiling_is_deterministic() {
    let a = to_json(&compile_file("small.map.json").def);
    let b = to_json(&compile_file("small.map.json").def);
    assert_eq!(a, b);
}

#[test]
fn a_later_area_wins_and_a_hill_keeps_off_forest() {
    let c = compiled(&json!({
        "areas": [
            { "id": "a1", "kind": "forest", "points": [[0, 0], [8, 0], [8, 12], [0, 12]] },
            { "id": "a2", "kind": "water", "points": [[4, 0], [8, 0], [8, 12], [4, 12]] }
        ],
        "hills": [{ "id": "h1", "height": 5, "points": [[0, 0], [16, 0], [16, 12], [0, 12]] }]
    }));
    assert_eq!(c.def.terrain[3], "TT~~^^^^");
}

#[test]
fn a_road_paints_over_open_forest_and_hill_but_not_water() {
    let c = compiled(&json!({
        "areas": [
            { "id": "a1", "kind": "forest", "points": [[4, 0], [8, 0], [8, 12], [4, 12]] },
            { "id": "a2", "kind": "water", "points": [[8, 0], [10, 0], [10, 12], [8, 12]] }
        ],
        "roads": [{ "id": "r1", "class": "track", "points": [[0, 6], [16, 6]] }]
    }));
    // A 3 m track along y = 6 covers the rows whose centers are 5 and 7 (rows 2 and 3).
    assert_eq!(c.def.terrain[1], "..TT~...");
    assert_eq!(c.def.terrain[2], "====~===");
    assert_eq!(c.def.terrain[3], "====~===");
    assert_eq!(c.def.terrain[4], "..TT~...");
}

#[test]
fn a_path_is_drawn_but_makes_no_road() {
    let c = compiled(&json!({
        "roads": [{ "id": "r1", "name": "Footpath", "class": "path", "points": [[0, 7], [16, 7]] }]
    }));
    assert!(c.def.terrain.iter().all(|row| !row.contains('=')));
    assert_eq!(strokes(&c).len(), 1);
}

#[test]
fn the_road_cells_are_the_ones_under_the_drawn_line() {
    // The game draws the road from the drawing, so the cells painted must be exactly those
    // within half the width of the drawn (rounded) points.
    let c = compiled(&json!({
        "roads": [{ "id": "r1", "class": "minor", "smooth": true,
                    "points": [[0, 2.3], [7.1, 9.7], [16, 4.9]] }]
    }));
    let [(line, width)] = strokes(&c)[..] else {
        panic!("one road drawn");
    };
    let mut expected = [false; 8 * 6];
    for cell in cells_near(line, width / 2.0, 2.0, 8, 6) {
        expected[cell.y as usize * 8 + cell.x as usize] = true;
    }
    for y in 0..6 {
        for x in 0..8 {
            assert_eq!(at(&c, x, y) == '=', expected[y * 8 + x], "cell ({x}, {y})");
        }
    }
    assert!(line.len() >= 9, "the curve is flattened: {}", line.len());
}

#[test]
fn a_road_that_bulges_off_the_map_is_kept_on_it() {
    let c = compiled(&json!({
        "roads": [{ "id": "r1", "class": "minor", "smooth": true,
                    "points": [[0, 1], [8, 0.2], [16, 1]] }]
    }));
    assert!(strokes(&c)[0].0.iter().all(|p| p[1] >= 0.0));
    assert_eq!(c.errors(), 0, "{:?}", messages(&c));
}

#[test]
fn rivers_streams_and_hedgerows_make_their_terrain() {
    let c = compiled(&json!({
        "areas": [{ "id": "a1", "kind": "forest", "points": [[0, 0], [16, 0], [16, 4], [0, 4]] }],
        "lines": [
            { "id": "l1", "kind": "river", "width": 6, "points": [[3, 0], [3, 12]] },
            { "id": "l2", "kind": "stream", "width": 4, "points": [[10, 0], [10, 12]] },
            { "id": "l3", "kind": "hedgerow", "width": 2, "points": [[0, 9], [16, 9]] }
        ]
    }));
    assert_eq!(
        c.def.terrain[0], "~~~TffTT",
        "a stream crosses forest as a ford"
    );
    assert_eq!(c.def.terrain[3], "~~~.ff..");
    assert_eq!(
        c.def.terrain[4], "~~~TffTT",
        "a hedgerow keeps off water and fords"
    );
}

#[test]
fn buildings_get_their_hp_and_capacity_from_their_footprint() {
    let c = compiled(&json!({
        "buildings": [
            { "id": "b1", "name": "Hut", "rect": [2, 2, 4, 4] },
            { "id": "b2", "name": "Inn", "rect": [8, 2, 6, 6], "hp": 500, "capacity": 9 }
        ]
    }));
    let d = &c.def.destructibles;
    assert!(
        matches!(d[0], DestructibleDef::Building { hp, capacity: 2, area, .. }
        if (hp - 60.0).abs() < 1e-6 && area.x == 1 && area.width == 2)
    );
    assert!(
        matches!(d[1], DestructibleDef::Building { hp, capacity: 9, .. } if (hp - 500.0).abs() < 1e-6)
    );
}

#[test]
fn rectangles_must_be_on_the_grid_unturned_and_big_enough() {
    let c = compiled(&json!({
        "buildings": [
            { "id": "b1", "name": "A", "rect": [1, 2, 4, 4] },
            { "id": "b2", "name": "B", "rect": [2, 2, 4, 4], "angle": 15 },
            { "id": "b3", "name": "C", "rect": [8, 2, 2, 6] }
        ]
    }));
    assert_eq!(
        messages(&c),
        [
            "error: buildings › \"A\" (b1): rect [1, 2, 4, 4] isn't on the 2 m grid; snap every value to a multiple of it",
            "error: buildings › \"B\" (b2): is turned by 15°; buildings and bridges can't be turned yet",
            "error: buildings › \"C\" (b3): is 2 × 6 m; its shorter side must be at least 4 m",
        ]
    );
    assert_eq!(c.def.destructibles, Vec::new());
}

#[test]
fn narrow_areas_are_warned_about_where_they_are_narrow() {
    let c = compiled(&json!({
        "areas": [{ "id": "a1", "name": "Strip", "kind": "forest",
                    "points": [[0, 0], [16, 0], [16, 4], [0, 4]] }]
    }));
    assert_eq!(
        messages(&c),
        ["warning: areas › \"Strip\" (a1): narrower than 6 m in 16 cells, first at (1, 1) m"]
    );
    assert_eq!(c.errors(), 0);
}

#[test]
fn simulation_problems_point_at_the_feature() {
    let c = compiled(&json!({
        "bridges": [{ "id": "x1", "name": "Dry", "rect": [4, 4, 8, 4] }]
    }));
    assert!(
        messages(&c)
            .iter()
            .any(|m| m.starts_with("error: bridges › \"Dry\" (x1): ")),
        "{:?}",
        messages(&c)
    );
}

#[test]
fn a_size_off_the_cell_grid_has_no_map() {
    let mut s = source(&json!({}));
    s.size.width = 15.0;
    let Err(problems) = compile(&s, &shipped()) else {
        panic!("compiled");
    };
    assert_eq!(
        problems[0].to_string(),
        "error: map: size.width is 15 m; it must be a whole number of 2 m cells, at most 1024"
    );
}

#[test]
fn unknown_fields_are_rejected() {
    let text = json!({ "format": 1, "name": "T", "cellSize": 2, "size": { "width": 4, "height": 4 },
                       "areas": [{ "id": "a", "kind": "forest", "points": [], "colour": "red" }] });
    let problem = parse(&text.to_string()).unwrap_err();
    assert!(
        problem.message.contains("unknown field `colour`"),
        "{problem}"
    );
}

#[test]
fn every_terrain_kind_in_the_style_is_written_with_its_symbol() {
    let c = compiled(&json!({}));
    let legend: Vec<Terrain> = c.def.legend.iter().map(|l| l.terrain).collect();
    assert_eq!(legend, Terrain::ALL);
}
