//! The gameplay warnings: one map per warning, and River town, the reference map, clean.

use serde_json::{Value, json};

use super::*;

/// A 200 × 100 m map (100 × 50 cells) in two sectors, wooded enough, with an entry at the
/// east edge, plus `extra` fields.
fn map(extra: &Value) -> Compiled {
    let mut s = json!({
        "format": 1, "name": "T", "cellSize": 2, "size": { "width": 200, "height": 100 },
        "areas": [
            { "id": "a1", "kind": "forest", "points": [[10, 10], [40, 10], [40, 40], [10, 40]] },
            { "id": "a2", "kind": "forest", "points": [[150, 60], [180, 60], [180, 90], [150, 90]] }
        ],
        "sectors": [
            { "id": "s1", "name": "West", "points": [[0, 0], [100, 0], [100, 100], [0, 100]] },
            { "id": "s2", "name": "East", "points": [[100, 0], [200, 0], [200, 100], [100, 100]] }
        ],
        "points": [
            { "id": "p1", "kind": "entry", "name": "Gate", "at": [199, 50] },
            { "id": "p2", "kind": "rally", "name": "W", "at": [20, 50] },
            { "id": "p3", "kind": "rally", "name": "E", "at": [180, 20] }
        ]
    });
    for (k, v) in extra.as_object().unwrap() {
        s[k] = v.clone();
    }
    let source = parse(&s.to_string()).unwrap_or_else(|p| panic!("{p}"));
    compile(&source, &shipped()).unwrap_or_else(|p| panic!("{}", report("test", &p)))
}

fn warnings(c: &Compiled) -> Vec<String> {
    assert_eq!(c.errors(), 0, "{}", report("test", &c.problems));
    messages(c)
}

#[test]
fn the_base_map_is_clean() {
    assert_eq!(warnings(&map(&json!({}))), Vec::<String>::new());
}

#[test]
fn water_nothing_crosses() {
    let w = warnings(&map(&json!({
        "lines": [{ "id": "l1", "name": "Moat", "kind": "river", "width": 8, "points": [[60, 0], [60, 100]] }]
    })));
    assert!(
        w.iter()
            .any(|m| m.starts_with("warning: lines › \"Moat\" (l1): has no bridge or ford")),
        "{w:?}"
    );
    let fordable = warnings(&map(&json!({
        "lines": [{ "id": "l1", "name": "Moat", "kind": "river", "width": 8, "points": [[60, 0], [60, 100]] }],
        "areas": [{ "id": "a9", "kind": "ford", "points": [[50, 40], [70, 40], [70, 60], [50, 60]] }]
    })));
    assert!(
        !fordable.iter().any(|m| m.contains("no bridge or ford")),
        "{fordable:?}"
    );
}

#[test]
fn roads_in_pieces() {
    let w = warnings(&map(&json!({
        "roads": [
            { "id": "r1", "name": "North lane", "class": "minor", "points": [[0, 20], [80, 20]] },
            { "id": "r2", "name": "South lane", "class": "minor", "points": [[120, 80], [200, 80]] }
        ]
    })));
    assert!(
        w.iter().any(|m| m
            .starts_with("warning: roads: form 2 separate networks: [North lane] [South lane]")),
        "{w:?}"
    );
}

#[test]
fn a_sector_without_cover() {
    let w = warnings(&map(&json!({ "areas": [] })));
    assert!(
        w.iter()
            .any(|m| m.starts_with("warning: sectors › \"West\" (s1): has 0.0% cover")),
        "{w:?}"
    );
}

#[test]
fn an_entry_next_to_another_sectors_rally_point() {
    let w = warnings(&map(&json!({
        "points": [
            { "id": "p1", "kind": "entry", "name": "Gate", "at": [120, 50] },
            { "id": "p2", "kind": "rally", "name": "W", "at": [90, 50] },
            { "id": "p3", "kind": "rally", "name": "E", "at": [180, 20] }
        ]
    })));
    assert!(
        w.iter().any(|m| m.starts_with(
            "warning: points › \"Gate\" (p1): is 30 m on foot from West's rally point"
        )),
        "{w:?}"
    );
}

#[test]
fn a_sector_no_vehicle_reaches() {
    // A stream (a ford: soldiers wade, vehicles can't) cuts the west sector off.
    let w = warnings(&map(&json!({
        "lines": [{ "id": "l1", "kind": "stream", "width": 6, "points": [[100, 0], [100, 100]] }]
    })));
    assert!(
        w.iter()
            .any(|m| m.starts_with("warning: sectors › \"West\" (s1): no vehicle can reach it")),
        "{w:?}"
    );
}

#[test]
fn river_town_is_clean_of_warnings() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../maps-src/river-town.map.json");
    let source = parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    let c = compile(&source, &shipped()).unwrap();
    assert_eq!(messages(&c), Vec::<String>::new());
}
