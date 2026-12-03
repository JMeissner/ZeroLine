//! `content/map-style.json`: what each kind of feature becomes in the simulation's grid and
//! how it looks, the widths and defaults the compiler fills in, and the minimum sizes it
//! checks.

mod paint;

use std::collections::BTreeMap;

use serde::Deserialize;
use sim::content::{MovementClassDef, MovementDef};
use sim::map::Terrain;

use crate::analysis::lint::LintRules;

use paint::opaque;
pub use paint::{ContourStyle, Edge, Halo, LabelStyle, StructurePaint};

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapStyle {
    /// Area kinds. An area paints its terrain over whatever is below it.
    pub areas: BTreeMap<String, AreaStyle>,
    pub hills: GroundRule,
    pub lines: BTreeMap<String, LineStyle>,
    pub roads: RoadStyle,
    pub min_width: MinWidths,
    pub destructibles: DestructibleDefaults,
    /// The colour of open ground.
    pub background: String,
    pub contours: ContourStyle,
    pub buildings: StructurePaint,
    pub bridges: StructurePaint,
    /// Text kinds: `place` and `water` (the source's labels), `road`, `contour`.
    pub labels: BTreeMap<String, LabelStyle>,
    /// The gameplay warnings' thresholds.
    pub lint: LintRules,
    /// The movement classes (`content/movement.json`), for the lint's vehicle check: not in
    /// the style file; set by `with_movement`.
    #[serde(skip)]
    pub movement: Vec<MovementClassDef>,
}

impl MapStyle {
    /// The style with the content's movement classes (`movement.json`'s text).
    pub fn with_movement(mut self, movement: &str) -> Result<MapStyle, String> {
        let def: MovementDef =
            serde_json::from_str(movement).map_err(|e| format!("isn't movement content: {e}"))?;
        self.movement = def.classes;
        Ok(self)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AreaStyle {
    pub terrain: Terrain,
    pub fill: String,
    #[serde(default = "opaque")]
    pub alpha: f64,
    #[serde(default)]
    pub edge: Option<Edge>,
}

/// The terrain a feature makes, and the terrains it may replace.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroundRule {
    pub terrain: Terrain,
    pub over: Vec<Terrain>,
}

impl GroundRule {
    pub fn paints_over(&self, t: Terrain) -> bool {
        self.over.contains(&t)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LineStyle {
    pub terrain: Terrain,
    pub over: Vec<Terrain>,
    /// Meters.
    pub min_width: f64,
    pub color: String,
    #[serde(default = "opaque")]
    pub alpha: f64,
}

impl LineStyle {
    pub fn rule(&self) -> GroundRule {
        GroundRule {
            terrain: self.terrain,
            over: self.over.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RoadStyle {
    /// Meters per lane.
    pub lane_width: f64,
    /// Meters on each side, beyond the lanes.
    pub shoulder: f64,
    /// The terrains a road that makes ground replaces.
    pub over: Vec<Terrain>,
    pub classes: BTreeMap<String, RoadClass>,
    /// Classes from bottom to top: a primary road is drawn over a track it crosses.
    pub draw_order: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RoadClass {
    pub lanes: u32,
    /// A fixed width for the class instead of lanes (tracks, paths).
    #[serde(default)]
    pub width: Option<f64>,
    /// What the road makes in the grid; `null` for a look-only path.
    pub terrain: Option<Terrain>,
    /// Meters; narrower roads are reported.
    pub min_width: f64,
    pub color: String,
    /// Meters on, meters off, …; empty for a solid line.
    #[serde(default)]
    pub dash: Vec<f64>,
}

impl RoadStyle {
    /// A road's width: its own, else its class's fixed width, else its lanes'.
    pub fn width(&self, class: &RoadClass, lanes: Option<u32>, width: Option<f64>) -> f64 {
        width.or(class.width).unwrap_or_else(|| {
            f64::from(lanes.unwrap_or(class.lanes)) * self.lane_width + 2.0 * self.shoulder
        })
    }
}

/// Meters. Narrower places are reported as warnings.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MinWidths {
    pub area: f64,
    pub hill: f64,
    pub sector: f64,
}

/// Defaults for what a building or bridge leaves out, and the smallest allowed.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DestructibleDefaults {
    pub hp_per_square_meter: f64,
    pub square_meters_per_soldier: f64,
    pub min_capacity: u32,
    pub max_capacity: u32,
    pub bridge_hp: f64,
    /// Meters: a building's shorter side, and a bridge's width.
    pub min_side: f64,
}

impl DestructibleDefaults {
    /// A building's hp from its footprint, rounded to 10.
    pub fn building_hp(&self, square_meters: f64) -> f64 {
        (square_meters * self.hp_per_square_meter / 10.0).round() * 10.0
    }

    /// How many soldiers fit in a building of this footprint.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped to u32 range
    pub fn capacity(&self, square_meters: f64) -> u32 {
        let fit = (square_meters / self.square_meters_per_soldier).floor();
        (fit.max(0.0).min(f64::from(u32::MAX)) as u32).clamp(self.min_capacity, self.max_capacity)
    }
}

/// The style shipped in `content/map-style.json`, for tests.
#[cfg(test)]
pub fn shipped() -> MapStyle {
    serde_json::from_str::<MapStyle>(include_str!("../../../content/map-style.json"))
        .expect("content/map-style.json is a valid style")
        .with_movement(include_str!("../../../content/movement.json"))
        .expect("content/movement.json is valid")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_style_loads_and_has_every_terrain_making_kind() {
        let style = shipped();
        for kind in ["open", "forest", "water", "ford", "field", "grass"] {
            assert!(style.areas.contains_key(kind), "{kind}");
        }
        for class in ["primary", "secondary", "minor", "track", "path"] {
            assert!(style.roads.classes.contains_key(class), "{class}");
        }
        assert_eq!(style.roads.classes["path"].terrain, None);
        let mut drawn = style.roads.draw_order.clone();
        drawn.sort();
        let classes: Vec<String> = style.roads.classes.keys().cloned().collect();
        assert_eq!(drawn, classes, "every class is drawn once");
        for kind in ["place", "water", "road", "contour"] {
            assert!(style.labels.contains_key(kind), "{kind}");
        }
    }

    #[test]
    fn road_width_comes_from_the_road_then_the_class_then_the_lanes() {
        let style = shipped();
        let secondary = &style.roads.classes["secondary"];
        assert!((style.roads.width(secondary, None, None) - 6.0).abs() < 1e-9);
        assert!((style.roads.width(secondary, Some(1), None) - 3.5).abs() < 1e-9);
        assert!((style.roads.width(secondary, Some(1), Some(4.0)) - 4.0).abs() < 1e-9);
        let track = &style.roads.classes["track"];
        assert!((style.roads.width(track, Some(3), None) - 3.0).abs() < 1e-9);
    }

    #[test]
    fn building_defaults_scale_with_the_footprint() {
        let d = shipped().destructibles;
        assert_eq!(d.capacity(8.0 * 8.0), 5);
        assert_eq!(d.capacity(16.0), d.min_capacity);
        assert_eq!(d.capacity(10_000.0), d.max_capacity);
        assert!((d.building_hp(100.0) - 350.0).abs() < 1e-9);
    }
}
