//! Bridges built where a road crosses water.

#![allow(clippy::many_single_char_names)] // cells as x, y, w, h

use serde_json::{Value, json};
use sim::map::DestructibleDef;

use super::*;

/// An 80 × 40 m map (40 × 20 cells) with one sector, plus `extra` fields.
fn wide(extra: &Value) -> Compiled {
    let mut s = json!({
        "format": 1, "name": "T", "cellSize": 2, "size": { "width": 80, "height": 40 },
        "sectors": [{ "id": "s1", "name": "All", "points": [[0, 0], [80, 0], [80, 40], [0, 40]] }],
        "points": [
            { "id": "p1", "kind": "entry", "name": "E", "at": [79, 1] },
            { "id": "p2", "kind": "rally", "name": "R", "at": [1, 1] }
        ]
    });
    for (k, v) in extra.as_object().unwrap() {
        s[k] = v.clone();
    }
    let source = parse(&s.to_string()).unwrap_or_else(|p| panic!("{p}"));
    compile(&source, &shipped()).unwrap_or_else(|p| panic!("{}", report("test", &p)))
}

/// The bridges of the compiled map: (name, cells x, y, width, height, hp).
fn bridges(c: &Compiled) -> Vec<(String, [u32; 4], f32)> {
    c.def
        .destructibles
        .iter()
        .filter_map(|d| match d {
            DestructibleDef::Bridge { name, area, hp } => {
                Some((name.clone(), [area.x, area.y, area.width, area.height], *hp))
            }
            DestructibleDef::Building { .. } => None,
        })
        .collect()
}

#[track_caller]
fn no_errors(c: &Compiled) {
    assert_eq!(c.errors(), 0, "{}", report("test", &c.problems));
}

const RIVER_NS: &str =
    r#"{ "id": "l1", "kind": "river", "width": 8, "points": [[40, 0], [40, 40]] }"#;

fn river_ns() -> Value {
    serde_json::from_str(RIVER_NS).unwrap()
}

#[test]
fn a_road_across_a_river_gets_a_bridge_along_it() {
    let c = wide(&json!({
        "lines": [river_ns()],
        "roads": [{ "id": "r1", "name": "Main road", "class": "secondary", "points": [[0, 20], [80, 20]] }]
    }));
    no_errors(&c);
    let b = bridges(&c);
    assert_eq!(b.len(), 1, "{b:?}");
    let (name, [x, y, w, h], hp) = &b[0];
    assert_eq!(name, "Main road bridge");
    assert_eq!((*x, *w), (18, 4), "over the river's four columns");
    assert_eq!(*h, 3, "as wide as the 6 m road");
    assert!((8..=10).contains(y), "on the road: {y}");
    assert!((hp - 400.0).abs() < 1e-6);
    assert_eq!(c.bridges[0].road, "r1");
    assert_eq!(c.bridges[0].n, 1);
    assert_eq!(c.bridges[0].rect, [36.0, f64::from(*y) * 2.0, 8.0, 6.0]);
    assert_eq!(c.drawing.structures.len(), 2, "drawn: a fill and an edge");
}

#[test]
fn a_road_running_north_gets_a_bridge_running_north() {
    let c = wide(&json!({
        "lines": [{ "id": "l1", "kind": "river", "width": 8, "points": [[0, 20], [80, 20]] }],
        "roads": [{ "id": "r1", "class": "minor", "points": [[40, 0], [40, 40]] }]
    }));
    no_errors(&c);
    let b = bridges(&c);
    let [(_, [_, y, w, h], _)] = b.as_slice() else {
        panic!("{b:?}");
    };
    assert_eq!((*y, *h), (8, 4));
    assert_eq!(*w, 2, "a 3.5 m road is two cells wide");
}

#[test]
fn a_diagonal_bank_is_covered_row_by_row() {
    let c = wide(&json!({
        "lines": [{ "id": "l1", "kind": "river", "width": 8, "points": [[30, 0], [50, 40]] }],
        "roads": [{ "id": "r1", "class": "secondary", "points": [[0, 20], [80, 20]] }]
    }));
    no_errors(&c);
    let b = bridges(&c);
    let [(_, [_, _, w, _], _)] = b.as_slice() else {
        panic!("{b:?}");
    };
    assert!(*w > 4, "longer than the water in one row: {w}");
}

#[test]
fn a_ford_gets_no_bridge() {
    let c = wide(&json!({
        "lines": [{ "id": "l1", "kind": "stream", "width": 4, "points": [[40, 0], [40, 40]] }],
        "roads": [{ "id": "r1", "class": "secondary", "points": [[0, 20], [80, 20]] }]
    }));
    no_errors(&c);
    assert_eq!(bridges(&c), Vec::new());
}

#[test]
fn a_hand_drawn_bridge_wins_and_keeps_the_destructibles_in_order() {
    let c = wide(&json!({
        "lines": [river_ns()],
        "roads": [
            { "id": "r1", "name": "Main road", "class": "secondary", "points": [[0, 20], [34, 20]] },
            { "id": "r2", "class": "secondary", "points": [[46, 20], [80, 20]] }
        ],
        "bridges": [{ "id": "x1", "name": "Old bridge", "rect": [34, 18, 12, 4] }],
        "buildings": [{ "id": "b1", "name": "Hut", "rect": [4, 4, 4, 4] }]
    }));
    no_errors(&c);
    let names: Vec<&str> = c
        .def
        .destructibles
        .iter()
        .map(DestructibleDef::name)
        .collect();
    assert_eq!(names, ["Old bridge", "Hut"]);
    assert_eq!(c.bridges, Vec::new());
}

#[test]
fn a_road_names_its_bridges_and_sets_their_hp() {
    let c = wide(&json!({
        "lines": [river_ns()],
        "roads": [{ "id": "r1", "name": "Main road", "class": "secondary", "points": [[0, 20], [80, 20]],
                    "bridges": [{ "name": "Stone bridge", "hp": 250 }] }],
        "buildings": [{ "id": "b1", "name": "Hut", "rect": [4, 4, 4, 4] }]
    }));
    no_errors(&c);
    let names: Vec<&str> = c
        .def
        .destructibles
        .iter()
        .map(DestructibleDef::name)
        .collect();
    assert_eq!(
        names,
        ["Stone bridge", "Hut"],
        "derived bridges before buildings"
    );
    assert!((bridges(&c)[0].2 - 250.0).abs() < 1e-6);
}

#[test]
fn a_crossing_with_no_land_beyond_it_is_an_error() {
    let c = wide(&json!({
        "areas": [{ "id": "a1", "kind": "water", "points": [[50, 0], [80, 0], [80, 40], [50, 40]] }],
        "roads": [{ "id": "r1", "name": "Main road", "class": "secondary", "points": [[0, 20], [80, 20]] }]
    }));
    assert!(
        messages(&c).contains(
            &"error: roads › \"Main road\" (r1): crosses water at (65, 20) m where no bridge fits"
                .to_owned()
        ),
        "{:?}",
        messages(&c)
    );
}

#[test]
fn two_crossings_get_numbered_bridges_and_unnamed_roads_get_numbers() {
    let c = wide(&json!({
        "lines": [
            { "id": "l1", "kind": "river", "width": 6, "points": [[20, 0], [20, 40]] },
            { "id": "l2", "kind": "river", "width": 6, "points": [[60, 0], [60, 40]] }
        ],
        "roads": [
            { "id": "r1", "name": "Main road", "class": "minor", "points": [[0, 10], [80, 10]] },
            { "id": "r2", "class": "minor", "points": [[0, 30], [80, 30]] }
        ]
    }));
    no_errors(&c);
    let names: Vec<String> = bridges(&c).into_iter().map(|b| b.0).collect();
    assert_eq!(
        names,
        [
            "Main road bridge",
            "Main road bridge 2",
            "Bridge 1",
            "Bridge 2"
        ]
    );
    assert_eq!(c.bridges[1].n, 2);
}

#[test]
fn a_skewed_crossing_is_warned_about() {
    let c = wide(&json!({
        "lines": [river_ns()],
        "roads": [{ "id": "r1", "class": "minor", "points": [[20, 0], [60, 40]] }]
    }));
    no_errors(&c);
    assert!(
        messages(&c)
            .iter()
            .any(|m| m.contains("45° off the grid; cross straighter")),
        "{:?}",
        messages(&c)
    );
}

#[test]
fn a_bridge_name_used_twice_is_an_error() {
    let c = wide(&json!({
        "lines": [river_ns()],
        "roads": [{ "id": "r1", "class": "minor", "points": [[0, 20], [80, 20]],
                    "bridges": [{ "name": "Hut" }] }],
        "buildings": [{ "id": "b1", "name": "Hut", "rect": [4, 4, 4, 4] }]
    }));
    assert!(
        messages(&c)
            .iter()
            .any(|m| m.starts_with("error: roads › (r1): bridge 1 \"Hut\"")),
        "{:?}",
        messages(&c)
    );
}

#[test]
fn a_bridge_is_proposed_where_the_click_is() {
    let s = parse(
        &json!({
            "format": 1, "name": "T", "cellSize": 2, "size": { "width": 80, "height": 40 },
            "lines": [river_ns()],
            "roads": [{ "id": "r1", "class": "secondary", "points": [[0, 20], [80, 20]] }]
        })
        .to_string(),
    )
    .unwrap();
    let rect = propose_bridge(&s, &shipped(), [41.0, 21.0]).unwrap();
    assert_eq!((rect[0], rect[2], rect[3]), (36.0, 8.0, 6.0));
    assert!(propose_bridge(&s, &shipped(), [10.0, 21.0]).is_err());
}
