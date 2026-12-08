//! Vector map sources (`maps-src/<name>.map.json`) → the simulation's `MapDef`.
//!
//! parse → frame (size) → ground (areas, hills, lines, roads) → sectors → buildings,
//! bridges, points → `sim::map::validate` (every semantic check) → problems located in the
//! source. Every problem is reported in one run. Curve maths and rasterization live here
//! once, for the CLI and (through WASM) the editor.

pub mod analysis;
mod contours;
pub mod crossings;
pub mod curve;
pub mod drawing;
pub mod edit;
mod ground;
pub mod mission;
mod objects;
pub mod overlay;
mod polyline;
pub mod problem;
pub mod raster;
mod sectors;
pub mod source;
pub mod style;
pub mod svg;
#[cfg(test)]
mod tests;
mod thin;
mod write;

use sim::map::{LegendEntry, MapDef, MapSubject, Terrain, write_rows};

use crate::crossings::DerivedBridge;
use crate::drawing::Drawing;
use crate::problem::{FeatureIndex, Place, Problem};
use crate::source::{FORMAT, MapSource, Point};
use crate::style::MapStyle;

pub use crate::problem::report;
pub use crate::write::source_json;

/// The symbol written for each terrain.
const SYMBOLS: [(Terrain, char); 6] = [
    (Terrain::Open, '.'),
    (Terrain::Road, '='),
    (Terrain::Forest, 'T'),
    (Terrain::Water, '~'),
    (Terrain::Ford, 'f'),
    (Terrain::Hill, '^'),
];

/// The map's grid: its size in cells and the size of a cell.
pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// Meters.
    pub cell: f64,
}

impl Frame {
    #[allow(clippy::cast_possible_truncation)] // a cell is a few meters
    fn cell_f32(&self) -> f32 {
        self.cell as f32
    }

    fn contains(&self, p: Point) -> bool {
        (0.0..=f64::from(self.width) * self.cell).contains(&p[0])
            && (0.0..=f64::from(self.height) * self.cell).contains(&p[1])
    }
}

/// A source that compiled: its `MapDef` (complete, though only valid without errors), its
/// look, and every problem found.
pub struct Compiled {
    pub def: MapDef,
    pub drawing: Drawing,
    /// The bridges built where roads cross water, in the order of the map's destructibles
    /// (after the hand-drawn bridges, before the buildings).
    pub bridges: Vec<DerivedBridge>,
    pub problems: Vec<Problem>,
}

impl Compiled {
    pub fn errors(&self) -> usize {
        self.problems.iter().filter(|p| p.is_error()).count()
    }
}

/// Reads a source file's text.
pub fn parse(text: &str) -> Result<MapSource, Problem> {
    serde_json::from_str(text)
        .map_err(|e| Problem::error(Place::Map, format!("isn't a map source: {e}")))
}

/// Reads a style file's text.
pub fn parse_style(text: &str) -> Result<MapStyle, String> {
    serde_json::from_str(text).map_err(|e| format!("isn't a map style: {e}"))
}

/// Compiles `source`. `Err` only when there's no grid to build (the format or size is
/// wrong); every other problem comes back with the map.
pub fn compile(source: &MapSource, style: &MapStyle) -> Result<Compiled, Vec<Problem>> {
    let frame = frame(source)?;
    let mut problems = Vec::new();
    let mut index = FeatureIndex::default();
    objects::ids(source, &mut problems);
    objects::names(source, &mut problems);

    let terrain = ground::paint(source, style, &frame, &mut problems);
    let bridges = crossings::bridges(source, style, &frame, &terrain, &mut problems);
    let sectors = sectors::sectors(source, style, &frame, &mut index, &mut problems);
    let destructibles =
        objects::destructibles(source, style, &frame, &bridges, &mut index, &mut problems);
    let points = objects::points(source, &mut index);
    objects::approaches(source, &mut problems);
    objects::labels(source, &frame, &mut problems);
    let drawing = drawing::draw(source, style, &frame, &bridges, &mut problems);

    let symbol = |t: &Terrain| {
        SYMBOLS
            .iter()
            .find(|(k, _)| k == t)
            .map(|&(_, s)| s)
            .expect("every terrain has a symbol")
    };
    let def = MapDef {
        name: source.name.clone(),
        cell_size: frame.cell_f32(),
        width: frame.width,
        height: frame.height,
        legend: SYMBOLS
            .iter()
            .map(|&(terrain, symbol)| LegendEntry {
                symbol: symbol.to_string(),
                terrain,
            })
            .collect(),
        terrain: write_rows(&terrain, symbol),
        sectors: sectors.defs,
        sector_grid: sectors.rows,
        destructibles,
        entries: points.entries,
        rally_points: points.rally_points,
        staging_points: points.staging_points,
        air_entries: points.air_entries,
    };
    if let Err(found) = sim::map::validate(&def) {
        problems.extend(
            found
                .iter()
                .filter(|p| relevant(&p.subject, &p.problem, sectors.ok))
                .map(|p| index.locate(p, frame.cell)),
        );
    }
    // The gameplay warnings need a map that builds.
    if !problems.iter().any(Problem::is_error)
        && let Ok(map) = sim::map::Map::load(&def)
    {
        problems.extend(analysis::lint::lint(source, style, &def, &map));
    }
    problem::sort(&mut problems);
    Ok(Compiled {
        def,
        drawing,
        bridges,
        problems,
    })
}

/// The bridge to draw by hand where a road of `source` crosses water nearest `at` (m), as
/// the compiler would build it, or why there's none.
pub fn propose_bridge(
    source: &MapSource,
    style: &MapStyle,
    at: Point,
) -> Result<source::Rect, String> {
    let frame = frame(source).map_err(|_| "The map's size is wrong".to_owned())?;
    let terrain = ground::paint(source, style, &frame, &mut Vec::new());
    crossings::propose(source, style, &frame, &terrain, at)
}

/// A map file's contents: pretty JSON with a trailing newline.
pub fn to_json(def: &MapDef) -> String {
    let mut json = serde_json::to_string_pretty(def).expect("a MapDef always serializes");
    json.push('\n');
    json
}

/// A drawing file's contents: compact JSON (it's long lists of coordinates) with a trailing
/// newline.
pub fn drawing_json(drawing: &Drawing) -> String {
    let mut json = serde_json::to_string(drawing).expect("a Drawing always serializes");
    json.push('\n');
    json
}

/// Whether a simulation problem adds something not reported already. Duplicate names are
/// reported here with every feature involved; when the sectors are broken, their grid has
/// stand-ins, so the sector checks would only repeat it.
fn relevant(subject: &MapSubject, problem: &str, sectors_ok: bool) -> bool {
    if problem == "name is used twice" {
        return false;
    }
    sectors_ok || !matches!(subject, MapSubject::Sector(_) | MapSubject::Cell(_))
}

/// The grid the source describes, or the problems that keep it from having one.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn frame(source: &MapSource) -> Result<Frame, Vec<Problem>> {
    let mut problems = Vec::new();
    if source.format != FORMAT {
        problems.push(Problem::error(
            Place::Map,
            format!(
                "format {} isn't known; this compiler reads format {FORMAT}",
                source.format
            ),
        ));
    }
    let cell = source.cell_size;
    if cell.is_nan() || cell <= 0.0 {
        problems.push(Problem::error(Place::Map, "cellSize must be more than 0 m"));
        return Err(problems);
    }
    let cells = |what: &str, meters: f64, problems: &mut Vec<Problem>| {
        let n = (meters / cell).round();
        if n.is_nan()
            || n < 1.0
            || (n * cell - meters).abs() > 1e-9
            || n > f64::from(sim::map::MAX_SIDE)
        {
            problems.push(Problem::error(
                Place::Map,
                format!(
                    "size.{what} is {meters} m; it must be a whole number of {cell} m cells, at most {}",
                    sim::map::MAX_SIDE
                ),
            ));
            return 0;
        }
        n as u32
    };
    let width = cells("width", source.size.width, &mut problems);
    let height = cells("height", source.size.height, &mut problems);
    if problems.is_empty() {
        Ok(Frame {
            width,
            height,
            cell,
        })
    } else {
        Err(problems)
    }
}
