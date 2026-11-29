//! The tileset (each tile's terrain) and the terrain tile layer (→ rows of symbols).

use serde_json::Value;
use sim::map::Terrain;

use super::{Frame, SYMBOLS};
use crate::import_map::report::{ImportProblem, Place};
use crate::import_map::tiled::{Layer, TiledMap, Tileset};

/// Tiled stores flips and rotations in a gid's top four bits.
const FLIP_BITS: u32 = 0xf000_0000;

/// The terrain of each tile in the tileset, by tile ID, with the tileset's first gid.
pub struct TerrainTiles {
    firstgid: u32,
    terrain: Vec<Option<Terrain>>,
}

pub fn tileset(
    map: &TiledMap,
    load: &dyn Fn(&str) -> Result<Tileset, String>,
    problems: &mut Vec<ImportProblem>,
) -> Option<TerrainTiles> {
    let mut map_problem = |message: String| problems.push(ImportProblem::at(Place::Map, message));
    let reference = match map.tilesets.as_slice() {
        [] => {
            map_problem("has no tileset; add maps-src/terrain.tsj".into());
            return None;
        }
        [one] => one,
        more => {
            map_problem(format!(
                "uses {} tilesets; use only terrain.tsj",
                more.len()
            ));
            return None;
        }
    };
    let Some(source) = &reference.source else {
        map_problem(
            "its tileset is embedded; use the external JSON tileset (terrain.tsj) instead".into(),
        );
        return None;
    };
    let json = std::path::Path::new(source)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("tsj") || e.eq_ignore_ascii_case("json"));
    if !json {
        map_problem(format!(
            "tileset \"{source}\" isn't JSON; export it as a JSON tileset (.tsj) and use that"
        ));
        return None;
    }
    let tileset = match load(source) {
        Ok(t) => t,
        Err(e) => {
            problems.push(ImportProblem::at(
                Place::Tileset,
                format!("can't read \"{source}\": {e}"),
            ));
            return None;
        }
    };

    let mut terrain = vec![None; tileset.tilecount as usize];
    let mut problem = |message: String| problems.push(ImportProblem::at(Place::Tileset, message));
    for tile in &tileset.tiles {
        let Some(slot) = terrain.get_mut(tile.id as usize) else {
            problem(format!("tile {} is past the tile count", tile.id));
            continue;
        };
        for p in tile.properties.iter().filter(|p| p.name != "terrain") {
            problem(format!("tile {}: unknown property \"{}\"", tile.id, p.name));
        }
        let Some(p) = tile.properties.iter().find(|p| p.name == "terrain") else {
            continue;
        };
        match p.value.as_str().and_then(Terrain::from_name) {
            Some(t) => *slot = Some(t),
            None => problem(format!(
                "tile {}: unknown terrain {}; use one of {}",
                tile.id,
                p.value,
                terrain_names()
            )),
        }
    }
    for (id, t) in terrain.iter().enumerate() {
        let listed_wrong = tileset.tiles.iter().any(|tile| {
            tile.id as usize == id && tile.properties.iter().any(|p| p.name == "terrain")
        });
        if t.is_none() && !listed_wrong {
            problem(format!("tile {id} has no \"terrain\" property"));
        }
    }
    Some(TerrainTiles {
        firstgid: reference.firstgid,
        terrain,
    })
}

fn terrain_names() -> String {
    SYMBOLS
        .iter()
        .map(|(t, _)| t.name())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The terrain layer as rows of symbols. `None` if it can't be read at all.
#[allow(clippy::cast_possible_truncation)] // tile indexes are below the map size
pub fn rows(
    layer: &Layer,
    frame: &Frame,
    tiles: &TerrainTiles,
    problems: &mut Vec<ImportProblem>,
) -> Option<Vec<String>> {
    let data = match &layer.data {
        Some(Value::Array(data)) if layer.encoding.as_deref().is_none_or(|e| e == "csv") => data,
        Some(_) => {
            let encoding = layer.encoding.as_deref().unwrap_or("base64");
            problems.push(ImportProblem::at(
                Place::Map,
                format!(
                    "tile layer \"terrain\" is stored as {encoding}; set Map → Map Properties → Tile Layer Format to CSV"
                ),
            ));
            return None;
        }
        None => {
            problems.push(ImportProblem::at(Place::Terrain, "has no tile data"));
            return None;
        }
    };
    let (width, height) = (frame.width, frame.height);
    if layer.width != Some(width)
        || layer.height != Some(height)
        || data.len() != width as usize * height as usize
    {
        problems.push(ImportProblem::at(
            Place::Terrain,
            format!(
                "has {} tiles, but the map is {width} × {height}",
                data.len()
            ),
        ));
        return None;
    }

    // Tile kinds of problem → (count, first tile).
    let mut empty = Tally::default();
    let mut flipped = Tally::default();
    let mut foreign = Tally::default();
    let mut cells = Vec::with_capacity(data.len());
    for (i, gid) in data.iter().enumerate() {
        let at = ((i % width as usize) as u32, (i / width as usize) as u32);
        let gid = gid
            .as_u64()
            .and_then(|g| u32::try_from(g).ok())
            .unwrap_or(0);
        if gid & FLIP_BITS != 0 {
            flipped.add(at);
        }
        let id = (gid & !FLIP_BITS).checked_sub(tiles.firstgid);
        let terrain = if gid == 0 {
            empty.add(at);
            None
        } else {
            // A tile without terrain is reported with the tileset.
            if let Some(t) = id.and_then(|id| tiles.terrain.get(id as usize)) {
                *t
            } else {
                foreign.add(at);
                None
            }
        };
        cells.push(terrain.unwrap_or(Terrain::Open));
    }
    empty.report("are empty", problems);
    flipped.report(
        "are flipped or rotated; place terrain tiles as they are",
        problems,
    );
    foreign.report("aren't from the terrain tileset", problems);

    let symbol = |t: &Terrain| {
        SYMBOLS
            .iter()
            .find(|(k, _)| k == t)
            .map_or('?', |&(_, s)| s)
    };
    Some(
        cells
            .chunks(width as usize)
            .map(|row| row.iter().map(symbol).collect())
            .collect(),
    )
}

/// Counts tiles with one kind of problem, remembering the first.
#[derive(Default)]
struct Tally {
    count: u32,
    first: Option<(u32, u32)>,
}

impl Tally {
    fn add(&mut self, at: (u32, u32)) {
        self.count += 1;
        self.first.get_or_insert(at);
    }

    /// `3 tiles are empty, first at tile (0, 5)`.
    fn report(&self, what: &str, problems: &mut Vec<ImportProblem>) {
        let Some((x, y)) = self.first else { return };
        let message = if self.count == 1 {
            format!("tile ({x}, {y}) {}", singular(what))
        } else {
            format!("{} tiles {what}, first at tile ({x}, {y})", self.count)
        };
        problems.push(ImportProblem::at(Place::Terrain, message));
    }
}

/// `are empty` → `is empty`, `aren't …` → `isn't …`.
fn singular(what: &str) -> String {
    if let Some(rest) = what.strip_prefix("aren't") {
        format!("isn't{rest}")
    } else if let Some(rest) = what.strip_prefix("are") {
        format!("is{rest}")
    } else {
        what.to_owned()
    }
}
