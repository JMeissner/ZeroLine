//! Tiled → `MapDef`: the tile layer becomes terrain rows, the object layers become sectors,
//! destructibles, entries and rally points, and roads (painted onto the terrain). Checks everything that is about Tiled itself (layers, tile
//! properties, shapes); the simulation's validator checks the rest.

mod objects;
pub(super) mod roads;
mod sectors;
mod terrain;

use serde_json::Value;
use sim::map::{LegendEntry, MapDef, Terrain};

use crate::import_map::report::{ImportProblem, ObjectIndex, Place};
use crate::import_map::tiled::{Layer, Property, TiledMap, Tileset};

/// The symbol the importer writes for each terrain.
const SYMBOLS: [(Terrain, char); 6] = [
    (Terrain::Open, '.'),
    (Terrain::Road, '='),
    (Terrain::Forest, 'T'),
    (Terrain::Water, '~'),
    (Terrain::Ford, 'f'),
    (Terrain::Hill, '^'),
];

/// The map's own properties.
const MAP_PROPERTIES: [&str; 2] = ["name", "cellSize"];

pub struct Conversion {
    /// The map as far as it could be read: complete when `problems` is empty. `None` when
    /// the terrain couldn't be read, which every later check needs.
    pub def: Option<MapDef>,
    pub problems: Vec<ImportProblem>,
    /// Which Tiled object each sector, destructible and entry came from.
    pub index: ObjectIndex,
    /// Whether the sector layer converted cleanly. If not, its grid has placeholders, and
    /// the simulation's sector checks would only repeat what's already reported.
    pub sectors_ok: bool,
}

/// What the converter needs to know about the map as a whole.
pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// Tile size in px (tiles are square).
    pub tile: f64,
    /// Cell size in meters.
    pub cell_size: f32,
}

/// Converts `map`. `load_tileset` reads the tileset file named in the map.
pub fn convert(
    map: &TiledMap,
    load_tileset: &dyn Fn(&str) -> Result<Tileset, String>,
) -> Conversion {
    let mut problems = Vec::new();
    let mut index = ObjectIndex::default();
    let done = |problems: Vec<ImportProblem>| Conversion {
        def: None,
        problems,
        index: ObjectIndex::default(),
        sectors_ok: false,
    };

    if map.orientation != "orthogonal" {
        problems.push(ImportProblem::at(
            Place::Map,
            format!(
                "is {}; set Map → Map Properties → Orientation to Orthogonal",
                map.orientation
            ),
        ));
    }
    if map.infinite {
        problems.push(ImportProblem::at(
            Place::Map,
            "is infinite; uncheck Map → Map Properties → Infinite",
        ));
        return done(problems);
    }
    if (map.tilewidth - map.tileheight).abs() > f64::EPSILON || map.tilewidth <= 0.0 {
        problems.push(ImportProblem::at(
            Place::Map,
            format!(
                "tiles are {} × {} px; they must be square",
                map.tilewidth, map.tileheight
            ),
        ));
        return done(problems);
    }

    let (name, cell_size) = map_properties(&map.properties, &mut problems);
    let frame = Frame {
        width: map.width,
        height: map.height,
        tile: map.tilewidth,
        cell_size,
    };
    let layers = layers(map, &mut problems);
    let tiles = terrain::tileset(map, load_tileset, &mut problems);
    let mut terrain = match (layers.terrain, tiles) {
        (Some(layer), Some(tiles)) => terrain::rows(layer, &frame, &tiles, &mut problems),
        _ => None,
    };
    let sectors = sectors::sectors(layers.sectors, &frame, &mut index, &mut problems);
    let destructibles =
        objects::destructibles(layers.destructibles, &frame, &mut index, &mut problems);
    let spawns = objects::spawns(layers.spawns, &frame, &mut index, &mut problems);
    let roads = roads::roads(layers.roads, &frame, &mut index, &mut problems);
    if let Some(rows) = &mut terrain {
        roads::paint(rows, &roads, cell_size);
    }

    let def = terrain.map(|terrain| MapDef {
        name,
        cell_size,
        width: map.width,
        height: map.height,
        legend: SYMBOLS
            .iter()
            .map(|&(terrain, symbol)| LegendEntry {
                symbol: symbol.to_string(),
                terrain,
            })
            .collect(),
        terrain,
        sectors: sectors.defs,
        sector_grid: sectors.grid,
        destructibles,
        entries: spawns.entries,
        rally_points: spawns.rally_points,
        staging_points: spawns.staging_points,
        roads,
    });
    Conversion {
        def,
        problems,
        index,
        sectors_ok: sectors.ok,
    }
}

/// `name` and `cellSize`, with stand-ins when they're missing (already reported).
fn map_properties(properties: &[Property], problems: &mut Vec<ImportProblem>) -> (String, f32) {
    let mut problem = |message: String| problems.push(ImportProblem::at(Place::Map, message));
    for p in properties {
        if !MAP_PROPERTIES.contains(&p.name.as_str()) {
            problem(format!(
                "unknown property \"{}\"; map properties are name and cellSize",
                p.name
            ));
        }
    }
    let find = |name: &str| properties.iter().find(|p| p.name == name);

    let name = match find("name").map(|p| &p.value) {
        Some(Value::String(s)) if !s.trim().is_empty() => s.clone(),
        Some(_) => {
            problem("property \"name\" must be a non-empty string".into());
            "(unnamed)".into()
        }
        None => {
            problem("has no property \"name\"; add it in Map → Map Properties".into());
            "(unnamed)".into()
        }
    };
    #[allow(clippy::cast_possible_truncation)] // a cell size is a small number of meters
    let cell_size = match find("cellSize").map(|p| (p.kind.as_str(), &p.value)) {
        Some(("float" | "int", Value::Number(n))) => n.as_f64().unwrap_or(0.0) as f32,
        Some(_) => {
            problem("property \"cellSize\" must be a float (meters per tile)".into());
            1.0
        }
        None => {
            problem(
                "has no property \"cellSize\"; add a float property (meters per tile) in Map → Map Properties"
                    .into(),
            );
            1.0
        }
    };
    (name, cell_size)
}

/// The layers the importer reads, each found by name: four it needs, and `roads`.
struct Layers<'a> {
    terrain: Option<&'a Layer>,
    sectors: Option<&'a Layer>,
    destructibles: Option<&'a Layer>,
    spawns: Option<&'a Layer>,
    roads: Option<&'a Layer>,
}

fn layers<'a>(map: &'a TiledMap, problems: &mut Vec<ImportProblem>) -> Layers<'a> {
    let mut problem = |message: String| problems.push(ImportProblem::at(Place::Map, message));
    // (name, kind, described, required)
    let expected = [
        ("terrain", "tilelayer", "a tile layer", true),
        ("sectors", "objectgroup", "an object layer", true),
        ("destructibles", "objectgroup", "an object layer", true),
        ("spawns", "objectgroup", "an object layer", true),
        ("roads", "objectgroup", "an object layer", false),
    ];
    for layer in &map.layers {
        if !expected.iter().any(|(name, ..)| *name == layer.name) {
            problem(format!(
                "unknown layer \"{}\"; the layers are terrain, sectors, destructibles, spawns and (optional) roads",
                layer.name
            ));
        }
    }
    let mut found = expected.map(|(name, kind, described, required)| {
        let mut matching = map.layers.iter().filter(|l| l.name == name);
        let layer = matching.next();
        if matching.next().is_some() {
            problem(format!("has more than one layer \"{name}\""));
        }
        match layer {
            None => {
                if required {
                    problem(format!("missing layer \"{name}\""));
                }
                None
            }
            Some(l) if l.kind != kind => {
                problem(format!("layer \"{name}\" must be {described}"));
                None
            }
            Some(l) => Some(l),
        }
    });
    Layers {
        terrain: found[0].take(),
        sectors: found[1].take(),
        destructibles: found[2].take(),
        spawns: found[3].take(),
        roads: found[4].take(),
    }
}
