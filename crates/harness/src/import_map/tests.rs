//! Importer tests: golden fixtures saved by Tiled, and one test per Tiled-level rule with
//! the map built in the test (`TiledFixture`).
//!
//! To update the golden files after an intended change: `BLESS=1 cargo test -p harness`.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::*;

mod roads;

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

#[test]
fn the_small_fixture_imports_to_its_golden_json() {
    let imported = import_file(&fixture("small.tmj")).unwrap_or_else(|problems| {
        panic!("{}", format_report("small.tmj", &problems));
    });
    assert_golden("small.json", &imported.json);
    assert_eq!(
        imported.summary,
        "16 × 10 cells (32 × 20 m), 2 sectors, 1 borders, 1 bridges, 1 buildings, 1 entries"
    );
}

#[test]
fn the_broken_fixture_reports_every_problem() {
    let Err(problems) = import_file(&fixture("broken.tmj")) else {
        panic!("broken.tmj imported");
    };
    let report = format_report("crates/harness/tests/maps/broken.tmj", &problems);
    assert_golden("broken.txt", &report);
}

#[test]
fn importing_is_deterministic() {
    let a = import_file(&fixture("small.tmj")).ok().unwrap().json;
    let b = import_file(&fixture("small.tmj")).ok().unwrap().json;
    assert_eq!(a, b);
}

/// A 5 × 2 Tiled map built in memory: open ground with a river in columns 2–3, one sector
/// covering everything, a bridge, one entry, one rally point. Tweak it, then look at `problems()`.
struct TiledFixture {
    map: Value,
    tileset: Value,
}

const T: f64 = 8.0;

impl TiledFixture {
    fn new() -> TiledFixture {
        let tiles: Vec<Value> = ["open", "road", "forest", "water", "ford", "hill"]
            .iter()
            .enumerate()
            .map(|(id, t)| json!({ "id": id, "properties": [{ "name": "terrain", "type": "string", "value": t }] }))
            .collect();
        TiledFixture {
            map: json!({
                "orientation": "orthogonal",
                "infinite": false,
                "width": 5,
                "height": 2,
                "tilewidth": T,
                "tileheight": T,
                "properties": [
                    { "name": "name", "type": "string", "value": "Fixture" },
                    { "name": "cellSize", "type": "float", "value": 2 }
                ],
                "tilesets": [{ "firstgid": 1, "source": "terrain.tsj" }],
                "layers": [
                    { "name": "terrain", "type": "tilelayer", "width": 5, "height": 2,
                      "data": [1, 1, 4, 4, 1, 1, 1, 4, 4, 1] },
                    { "name": "sectors", "type": "objectgroup", "objects": [
                        { "id": 1, "name": "All", "x": 0, "y": 0, "width": 5.0 * T, "height": 2.0 * T }
                    ] },
                    { "name": "destructibles", "type": "objectgroup", "objects": [
                        { "id": 2, "name": "Bridge", "type": "bridge", "x": T, "y": 0, "width": 3.0 * T, "height": T,
                          "properties": [{ "name": "hp", "type": "float", "value": 100 }] }
                    ] },
                    { "name": "spawns", "type": "objectgroup", "objects": [
                        { "id": 3, "name": "Gate", "type": "entry", "point": true, "x": 4, "y": 4 },
                        { "id": 4, "name": "Camp", "type": "rally", "point": true, "x": 36, "y": 4 }
                    ] }
                ]
            }),
            tileset: json!({ "tilecount": 6, "tiles": tiles }),
        }
    }

    /// The value at a JSON pointer, for editing: `f.at("/layers/0/data/3")`.
    fn at(&mut self, pointer: &str) -> &mut Value {
        self.map
            .pointer_mut(pointer)
            .unwrap_or_else(|| panic!("no {pointer} in the fixture"))
    }

    /// Adds an object to the layer at `layer` (1 sectors, 2 destructibles, 3 spawns).
    fn object(mut self, layer: usize, object: Value) -> TiledFixture {
        self.at(&format!("/layers/{layer}/objects"))
            .as_array_mut()
            .unwrap()
            .push(object);
        self
    }

    fn import(&self) -> Result<Imported, Vec<ImportProblem>> {
        let map: tiled::TiledMap = serde_json::from_value(self.map.clone()).unwrap();
        let tileset = self.tileset.clone();
        let load = move |source: &str| -> Result<tiled::Tileset, String> {
            assert_eq!(source, "terrain.tsj");
            serde_json::from_value(tileset.clone()).map_err(|e| e.to_string())
        };
        import_tiled(&map, &load)
    }

    fn problems(&self) -> Vec<String> {
        match self.import() {
            Ok(_) => Vec::new(),
            Err(problems) => problems.iter().map(ToString::to_string).collect(),
        }
    }
}

#[track_caller]
fn assert_reports(f: &TiledFixture, expected: &str) {
    let found = f.problems();
    assert!(
        found.iter().any(|p| p == expected),
        "expected `{expected}`, got {found:#?}"
    );
}

fn building(id: u32, name: &str, x: f64, y: f64) -> Value {
    json!({ "id": id, "name": name, "type": "building", "x": x, "y": y, "width": T, "height": T,
            "properties": [{ "name": "hp", "type": "float", "value": 50 }, { "name": "capacity", "type": "int", "value": 2 }] })
}

#[test]
fn the_fixture_itself_imports() {
    let f = TiledFixture::new();
    assert_eq!(f.problems(), Vec::<String>::new());
    let json = f.import().ok().unwrap().json;
    assert!(json.contains("\"..~~.\""), "{json}");
}

#[test]
fn a_base64_layer() {
    let mut f = TiledFixture::new();
    *f.at("/layers/0/data") = json!("AQAAAAEAAAA=");
    *f.at("/layers/0")
        .as_object_mut()
        .unwrap()
        .entry("encoding")
        .or_insert(json!(null)) = json!("base64");
    assert_reports(
        &f,
        "map: tile layer \"terrain\" is stored as base64; set Map → Map Properties → Tile Layer Format to CSV",
    );
}

#[test]
fn an_infinite_map() {
    let mut f = TiledFixture::new();
    *f.at("/infinite") = json!(true);
    assert_eq!(
        f.problems(),
        ["map: is infinite; uncheck Map → Map Properties → Infinite"]
    );
}

#[test]
fn a_missing_and_an_unknown_layer() {
    let mut f = TiledFixture::new();
    let layers = f.at("/layers").as_array_mut().unwrap();
    layers.remove(3);
    layers.push(json!({ "name": "notes", "type": "objectgroup", "objects": [] }));
    assert_reports(&f, "map: missing layer \"spawns\"");
    assert_reports(
        &f,
        "map: unknown layer \"notes\"; the layers are terrain, sectors, destructibles, spawns and (optional) roads",
    );
}

#[test]
fn a_tile_without_terrain() {
    let mut f = TiledFixture::new();
    f.tileset["tiles"][4]["properties"] = json!([]);
    f.tileset["tiles"][5]["properties"][0]["value"] = json!("lava");
    assert_reports(&f, "tileset: tile 4 has no \"terrain\" property");
    assert_reports(
        &f,
        "tileset: tile 5: unknown terrain \"lava\"; use one of open, road, forest, water, ford, hill",
    );
}

#[test]
fn an_embedded_or_xml_tileset() {
    let mut f = TiledFixture::new();
    *f.at("/tilesets/0") = json!({ "firstgid": 1, "tilecount": 6, "tiles": [] });
    assert_reports(
        &f,
        "map: its tileset is embedded; use the external JSON tileset (terrain.tsj) instead",
    );
    *f.at("/tilesets/0") = json!({ "firstgid": 1, "source": "terrain.tsx" });
    assert_reports(
        &f,
        "map: tileset \"terrain.tsx\" isn't JSON; export it as a JSON tileset (.tsj) and use that",
    );
}

#[test]
fn flipped_and_empty_tiles() {
    let mut f = TiledFixture::new();
    *f.at("/layers/0/data/1") = json!(0x8000_0001_u32);
    *f.at("/layers/0/data/3") = json!(0x2000_0001_u32);
    *f.at("/layers/0/data/9") = json!(0);
    assert_reports(
        &f,
        "terrain: 2 tiles are flipped or rotated; place terrain tiles as they are, first at tile (1, 0)",
    );
    assert_reports(&f, "terrain: tile (4, 1) is empty");
}

#[test]
fn a_rotated_object() {
    let f = TiledFixture::new().object(2, {
        let mut b = building(10, "Hut", 4.0 * T, T);
        b["rotation"] = json!(45);
        b
    });
    assert_reports(
        &f,
        "destructibles › \"Hut\" (#10): is rotated by 45°; destructibles can't be rotated",
    );
}

#[test]
fn an_off_grid_rectangle() {
    let f = TiledFixture::new().object(2, building(10, "Hut", 4.0 * T + 2.5, T));
    assert_reports(
        &f,
        "destructibles › \"Hut\" (#10): is not on the tile grid (x 34.5, y 8, 8 × 8 px); turn on View → Snapping → Snap to Grid",
    );
}

#[test]
fn an_unknown_type() {
    let f = TiledFixture::new()
        .object(2, {
            let mut b = building(10, "Tower", 4.0 * T, T);
            b["type"] = json!("tower");
            b
        })
        .object(3, json!({ "id": 11, "name": "Back door", "class": "exit", "point": true, "x": 36, "y": 12 }));
    assert_reports(
        &f,
        "destructibles › \"Tower\" (#10): unknown type \"tower\"; use bridge or building",
    );
    // Tiled 1.9 wrote the class as `class`.
    assert_reports(
        &f,
        "spawns › \"Back door\" (#11): unknown type \"exit\"; spawns are of type entry, rally or staging",
    );
}

#[test]
fn missing_or_non_numeric_hp() {
    let f = TiledFixture::new()
        .object(2, {
            let mut b = building(10, "Hut", 4.0 * T, T);
            b["properties"] = json!([{ "name": "capacity", "type": "int", "value": 2 }]);
            b
        })
        .object(2, {
            let mut b = building(11, "Shed", 0.0, T);
            b["properties"][0] = json!({ "name": "hp", "type": "string", "value": "lots" });
            b
        });
    assert_reports(
        &f,
        "destructibles › \"Hut\" (#10): has no \"hp\" property; add a float property",
    );
    assert_reports(
        &f,
        "destructibles › \"Shed\" (#11): \"hp\" must be a number",
    );
}

#[test]
fn unknown_properties() {
    let mut f = TiledFixture::new();
    f.at("/layers/2/objects/0/properties")
        .as_array_mut()
        .unwrap()
        .push(json!({ "name": "capacity", "type": "int", "value": 4 }));
    f.at("/properties")
        .as_array_mut()
        .unwrap()
        .push(json!({ "name": "author", "type": "string", "value": "me" }));
    assert_reports(
        &f,
        "destructibles › \"Bridge\" (#2): unknown property \"capacity\"; it has only hp",
    );
    assert_reports(
        &f,
        "map: unknown property \"author\"; map properties are name and cellSize",
    );
}

#[test]
fn a_duplicate_name() {
    let f = TiledFixture::new()
        .object(2, building(10, "Hut", 4.0 * T, T))
        .object(2, building(11, "Hut", 0.0, T));
    assert_eq!(
        f.problems(),
        ["destructibles › \"Hut\" (#10) and \"Hut\" (#11): have the same name"]
    );
}

#[test]
fn gaps_and_overlaps_between_sectors() {
    let mut f = TiledFixture::new();
    // "All" now covers columns 0–2; "East" covers 2–3 (overlapping column 2); column 4 is in none.
    *f.at("/layers/1/objects/0/width") = json!(3.0 * T);
    let f = f.object(
        1,
        json!({ "id": 10, "name": "East", "x": 2.0 * T, "y": 0,
                "polygon": [{ "x": 0, "y": 0 }, { "x": 2.0 * T, "y": 0 }, { "x": 2.0 * T, "y": 2.0 * T }, { "x": 0, "y": 2.0 * T }] }),
    );
    assert_eq!(
        f.problems(),
        [
            "sectors: 2 cells are in no sector, first at tile (4, 0)",
            "sectors › \"All\" (#1) and \"East\" (#10): overlap in 2 cells, first at tile (2, 0)",
        ]
    );
}

#[test]
fn rally_points() {
    let mut f = TiledFixture::new();
    *f.at("/layers/3/objects/1/x") = json!(20); // on the river, beside the bridge
    *f.at("/layers/3/objects/1/y") = json!(12);
    let f = f.object(
        3,
        json!({ "id": 12, "name": "Yard", "type": "rally", "x": 4, "y": 4, "width": T, "height": T }),
    );
    assert_eq!(
        f.problems(),
        [
            "spawns › \"Camp\" (#4): is on water, at tile (2, 1)",
            "spawns › \"Yard\" (#12): is a rectangle; rally points are points",
        ]
    );
    let mut f = TiledFixture::new();
    f.at("/layers/3/objects").as_array_mut().unwrap().pop();
    assert_eq!(f.problems(), ["sectors › \"All\" (#1): has no rally point"]);
}

#[test]
fn simulation_problems_point_at_the_tiled_object() {
    let mut f = TiledFixture::new();
    *f.at("/layers/2/objects/0/width") = json!(2.0 * T); // now ends on the river
    assert_eq!(
        f.problems(),
        ["destructibles › \"Bridge\" (#2): doesn't reach land on its east end"]
    );
}

#[test]
fn staging_points() {
    let f = TiledFixture::new().object(
        3,
        json!({ "id": 12, "name": "Yard", "type": "staging", "point": true, "x": 4, "y": 12 }),
    );
    let imported = f.import().ok().unwrap();
    let def: sim::MapDef = serde_json::from_str(&imported.json).unwrap();
    assert_eq!(def.staging_points.len(), 1);
    assert_eq!(def.staging_points[0].name, "Yard");
    assert_eq!(def.staging_points[0].at, sim::core::math::vec2(1.0, 3.0));
    let f = TiledFixture::new()
        .object(
            3,
            json!({ "id": 12, "name": "Yard", "type": "staging", "point": true, "x": 4, "y": 12 }),
        )
        .object(
            3,
            json!({ "id": 13, "name": "Lane", "type": "staging", "point": true, "x": 36, "y": 12 }),
        )
        .object(
            3,
            json!({ "id": 14, "name": "Pond", "type": "staging", "point": true, "x": 20, "y": 4 }),
        );
    assert_eq!(
        f.problems(),
        [
            "sectors › \"All\" (#1): has 3 staging points: Yard, Lane, Pond",
            "spawns › \"Pond\" (#14): is on bridge \"Bridge\", at tile (2, 0)",
        ]
    );
}
