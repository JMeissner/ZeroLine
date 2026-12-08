//! The map source format (`maps-src/<name>.map.json`): vectors in meters, y down, north
//! first. Only data; `compile` turns it into a `MapDef`.
//!
//! Every feature has an `id`, unique in the file, that problems and the editor refer to.
//! Features the game shows or missions name (sectors, bridges, entries, …) also have a
//! `name`. Kinds and road classes are strings checked against `content/map-style.json`, so
//! a new look-only kind needs no code.

use serde::{Deserialize, Serialize};

/// A point in meters: `[x, y]`.
pub type Point = [f64; 2];

/// `Point` and `Rect` for the generated TypeScript types (aliases aren't derived).
#[cfg(feature = "ts")]
#[wasm_bindgen::prelude::wasm_bindgen(typescript_custom_section)]
const TS_ALIASES: &str = "export type Point = [number, number];
export type Rect = [number, number, number, number];";

/// The only format version so far.
pub const FORMAT: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapSource {
    pub format: u32,
    pub name: String,
    /// Width of one cell of the simulation's grid, in meters.
    pub cell_size: f64,
    /// In meters; each a multiple of `cell_size`.
    pub size: Size,
    /// The height of open ground in meters, for contour labels.
    #[serde(default)]
    pub elevation: f64,
    /// Terrain polygons, painted in list order: a later one wins.
    #[serde(default)]
    pub areas: Vec<Area>,
    #[serde(default)]
    pub hills: Vec<Hill>,
    /// Rivers, streams and hedgerows: lines with a width.
    #[serde(default)]
    pub lines: Vec<Line>,
    #[serde(default)]
    pub roads: Vec<Road>,
    #[serde(default)]
    pub buildings: Vec<Building>,
    #[serde(default)]
    pub bridges: Vec<Bridge>,
    /// Together they cover every cell exactly once.
    #[serde(default)]
    pub sectors: Vec<Sector>,
    /// Entries, rally points and staging points.
    #[serde(default)]
    pub points: Vec<MapPoint>,
    /// Where the enemy is expected to come from: an entry and the way it takes.
    #[serde(default)]
    pub approaches: Vec<Approach>,
    #[serde(default)]
    pub labels: Vec<Label>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

/// A line or ring through `points`, borrowed from a feature. With `smooth` it's a curve
/// through every point except those in `corners`, which stay sharp; without, it's straight
/// segments.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Path<'a> {
    pub points: &'a [Point],
    pub smooth: bool,
    /// Indices into `points`.
    pub corners: &'a [usize],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Area {
    pub id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// A key of `areas` in the style: `forest`, `water`, `field`, …
    pub kind: String,
    pub points: Vec<Point>,
    #[serde(default)]
    pub smooth: bool,
    /// Indices into `points` that stay sharp when `smooth`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub corners: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Hill {
    pub id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Meters above the ground around it.
    pub height: f64,
    pub points: Vec<Point>,
    #[serde(default)]
    pub smooth: bool,
    /// Indices into `points` that stay sharp when `smooth`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub corners: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Line {
    pub id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// A key of `lines` in the style: `river`, `stream`, `hedgerow`.
    pub kind: String,
    /// In meters.
    pub width: f64,
    pub points: Vec<Point>,
    #[serde(default)]
    pub smooth: bool,
    /// Indices into `points` that stay sharp when `smooth`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub corners: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Road {
    pub id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// A key of `roads.classes` in the style: `primary`, `secondary`, `minor`, `track`, `path`.
    pub class: String,
    /// The class's lanes when left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lanes: Option<u32>,
    /// Overrides the width from class and lanes, in meters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    pub points: Vec<Point>,
    #[serde(default)]
    pub smooth: bool,
    /// Indices into `points` that stay sharp when `smooth`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub corners: Vec<usize>,
    /// Where the road crosses water a bridge is built; these name them, or set their hp,
    /// crossing by crossing along the road.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bridges: Vec<RoadBridge>,
}

/// A bridge the compiler builds where a road crosses water: what it's called and how much it
/// takes, both optional (`<road name> bridge`, the style's hp).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RoadBridge {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hp: Option<f64>,
}

/// `[x, y, width, height]` in meters, on the cell grid.
pub type Rect = [f64; 4];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Building {
    pub id: String,
    pub name: String,
    pub rect: Rect,
    /// Degrees. Only 0 is supported so far.
    #[serde(default)]
    pub angle: f64,
    /// Derived from the footprint when left out (style `destructibles`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hp: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capacity: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Bridge {
    pub id: String,
    pub name: String,
    pub rect: Rect,
    /// Degrees. Only 0 is supported so far.
    #[serde(default)]
    pub angle: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hp: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sector {
    pub id: String,
    pub name: String,
    pub points: Vec<Point>,
    #[serde(default)]
    pub smooth: bool,
    /// Indices into `points` that stay sharp when `smooth`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub corners: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum PointKind {
    /// Where attackers enter the map.
    Entry,
    /// A sector's rally point: exactly one per sector.
    Rally,
    /// Where the attacker gathers before a push out of the sector: at most one per sector.
    Staging,
    /// Where aircraft fly in from, at the map's edge (plan M15, Decision 7).
    AirEntry,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapPoint {
    pub id: String,
    pub kind: PointKind,
    pub name: String,
    pub at: Point,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Approach {
    pub id: String,
    /// The name of an entry point.
    pub entry: String,
    pub points: Vec<Point>,
    #[serde(default)]
    pub smooth: bool,
    /// Indices into `points` that stay sharp when `smooth`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub corners: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Label {
    pub id: String,
    /// `place`, `water`, … (the style decides how each looks).
    pub kind: String,
    pub text: String,
    pub at: Point,
    /// Degrees, clockwise.
    #[serde(default)]
    pub angle: f64,
}

/// The features drawn along a path.
macro_rules! has_path {
    ($($t:ty),*) => {$(
        impl $t {
            pub fn path(&self) -> Path<'_> {
                Path { points: &self.points, smooth: self.smooth, corners: &self.corners }
            }
        }
    )*};
}
has_path!(Area, Hill, Line, Road, Sector, Approach);
