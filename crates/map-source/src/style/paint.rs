//! How things look: colours as `#rrggbb` with a separate alpha, widths and text sizes in
//! meters (they scale with the map). After `maptiler-basic-gl-style`; the contour lines
//! are this game's own.

use serde::Deserialize;

pub(super) fn opaque() -> f64 {
    1.0
}

/// A line along a shape's edge.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Edge {
    pub color: String,
    #[serde(default = "opaque")]
    pub alpha: f64,
    /// Meters.
    pub width: f64,
    /// Meters on, meters off, …; empty for a solid line.
    #[serde(default)]
    pub dash: Vec<f64>,
}

/// A building's or bridge's look: a fill and its edge.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StructurePaint {
    pub fill: String,
    #[serde(default = "opaque")]
    pub alpha: f64,
    pub edge: Edge,
}

/// The contour lines drawn from the hills.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ContourStyle {
    /// Meters of height between two lines.
    pub interval: f64,
    /// Every this many lines is an index line: thicker, with its height written on it.
    pub index_every: u32,
    /// Meters between the heights the lines are traced from.
    pub resolution: f64,
    /// Lines shorter than this many meters are left out.
    pub min_length: f64,
    pub color: String,
    #[serde(default = "opaque")]
    pub alpha: f64,
    pub width: f64,
    pub index_width: f64,
}

/// One kind of text.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LabelStyle {
    /// Meters, the height of the text.
    pub size: f64,
    pub color: String,
    #[serde(default)]
    pub halo: Option<Halo>,
    #[serde(default)]
    pub uppercase: bool,
    /// Meters along a line between two of its labels.
    #[serde(default = "far")]
    pub spacing: f64,
}

fn far() -> f64 {
    f64::INFINITY
}

/// An outline around text in another colour, so it reads over anything.
#[derive(Clone, Debug, PartialEq, serde::Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Halo {
    pub color: String,
    /// Meters.
    pub width: f64,
}
