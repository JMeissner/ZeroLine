//! The `roads` layer: polylines with a width, painted onto the terrain.

use serde_json::{Value, json};

use super::{T, TiledFixture, assert_reports};
use crate::import_map::convert::roads::paint;
use sim::core::math::vec2;
use sim::map::RoadDef;

fn with_roads(objects: &Value) -> TiledFixture {
    let mut f = TiledFixture::new();
    f.at("/layers")
        .as_array_mut()
        .unwrap()
        .push(json!({ "name": "roads", "type": "objectgroup", "objects": objects }));
    f
}

fn road(id: u32, name: &str, width: f64, points: &[(f64, f64)]) -> Value {
    let points: Vec<Value> = points
        .iter()
        .map(|&(x, y)| json!({ "x": x, "y": y }))
        .collect();
    json!({ "id": id, "name": name, "type": "road", "x": 0, "y": 0, "polyline": points,
            "properties": [{ "name": "width", "type": "float", "value": width }] })
}

#[test]
fn a_diagonal_line_paints_the_cells_within_half_its_width_and_no_others() {
    let open = || vec![".".repeat(6); 6];
    let diagonal = |width| RoadDef {
        name: "Lane".into(),
        width,
        points: vec![vec2(0.0, 0.0), vec2(12.0, 12.0)],
    };
    // 2 m cells: the diagonal's own cells have their centers on it; their neighbours' are
    // √2 m away.
    let mut rows = open();
    paint(&mut rows, &[diagonal(2.0)], 2.0);
    assert_eq!(
        rows,
        ["=.....", ".=....", "..=...", "...=..", "....=.", ".....="]
    );
    let mut rows = open();
    paint(&mut rows, &[diagonal(3.0)], 2.0);
    assert_eq!(
        rows,
        ["==....", "===...", ".===..", "..===.", "...===", "....=="]
    );
}

#[test]
fn a_road_over_water_leaves_the_water_and_is_kept_as_a_line() {
    // Across the fixture's top row (y = 1 m), 2 m wide: the river stays.
    let f = with_roads(&json!([road(
        10,
        "Main road",
        2.0,
        &[(0.0, 4.0), (5.0 * T, 4.0)]
    )]));
    let imported = f.import().unwrap_or_else(|p| panic!("{p:?}"));
    let def: sim::MapDef = serde_json::from_str(&imported.json).unwrap();
    assert_eq!(def.terrain, ["==~~=", "..~~."]);
    assert_eq!(
        def.roads,
        [RoadDef {
            name: "Main road".into(),
            width: 2.0,
            points: vec![vec2(0.0, 1.0), vec2(10.0, 1.0)],
        }]
    );
}

#[test]
fn a_map_without_roads_has_none() {
    let json = TiledFixture::new().import().ok().unwrap().json;
    assert!(!json.contains("roads"), "{json}");
}

#[test]
fn each_broken_road_says_why() {
    let rectangle = json!({ "id": 14, "name": "Box", "type": "road", "x": 0, "y": 0, "width": T, "height": T,
                            "properties": [{ "name": "width", "type": "float", "value": 2 }] });
    let mut lane = road(15, "Lane", 2.0, &[(0.0, 0.0), (T, T)]);
    lane["type"] = json!("path");
    let f = with_roads(&json!([
        road(10, "Short", 2.0, &[(0.0, 0.0)]),
        road(11, "Thin", 0.0, &[(0.0, 0.0), (T, 0.0)]),
        road(12, "Out", 2.0, &[(0.0, 0.0), (9.0 * T, 0.0)]),
        rectangle,
        lane,
    ]));
    assert_reports(
        &f,
        "roads › \"Short\" (#10): has 1 points; a road needs two or more",
    );
    assert_reports(
        &f,
        "roads › \"Thin\" (#11): \"width\" must be more than 0 m, got 0",
    );
    assert_reports(
        &f,
        "roads › \"Out\" (#12): point (18, 0) m is outside the map",
    );
    assert_reports(
        &f,
        "roads › \"Box\" (#14): is a rectangle; roads are polylines",
    );
    assert_reports(
        &f,
        "roads › \"Lane\" (#15): unknown type \"path\"; roads are of type road",
    );
}
