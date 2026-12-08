//! `MapDef`: the map file format (`content/maps/*.json`), built by `harness map build`.
//!
//! Grids are stored as rows of one-character symbols, with the legend in the file, so a
//! map stays readable and diffable. Everything is in cells except entry, rally and staging
//! points (meters). How the map looks is not here: `harness map build` writes it beside the
//! map, as `<name>.drawing.json` and `<name>.svg`.
//! `validate` (in `validate.rs`) checks all of it; nothing here has logic.

use serde::{Deserialize, Serialize};

use crate::core::math::{Scalar, Vec2};
use crate::map::terrain::Terrain;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct MapDef {
    pub name: String,
    /// Width of one cell, in meters.
    pub cell_size: Scalar,
    /// Size in cells.
    pub width: u32,
    pub height: u32,
    /// Which symbol in `terrain` stands for which terrain.
    pub legend: Vec<LegendEntry>,
    /// `height` rows of `width` symbols, north (y = 0) first.
    pub terrain: Vec<String>,
    pub sectors: Vec<SectorDef>,
    /// `height` rows of `width` sector keys.
    pub sector_grid: Vec<String>,
    pub destructibles: Vec<DestructibleDef>,
    /// Where attackers enter the map.
    pub entries: Vec<EntryDef>,
    /// One per sector: where shaken squads of the side holding it run to, and where waves
    /// arrive once the attacker has taken it.
    pub rally_points: Vec<RallyPointDef>,
    /// At most one per sector: where the attacker gathers before a push out of it. A sector
    /// without one gathers at its rally point.
    #[serde(default)]
    pub staging_points: Vec<StagingPointDef>,
    /// Where aircraft fly in from, at the map's edge (plan M15, Decision 7). A mission
    /// names the ones each side flies from.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub air_entries: Vec<AirEntryDef>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct LegendEntry {
    /// One printable ASCII character.
    pub symbol: String,
    pub terrain: Terrain,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct SectorDef {
    /// The sector's symbol in `sectorGrid`: one printable ASCII character.
    pub key: String,
    pub name: String,
}

/// A bridge or a building. Its `area` is its only shape: the terrain under it is what's
/// left when it's destroyed (water under a bridge, ground under a building).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum DestructibleDef {
    Bridge {
        name: String,
        area: CellArea,
        hp: Scalar,
    },
    Building {
        name: String,
        area: CellArea,
        hp: Scalar,
        /// How many soldiers fit inside.
        capacity: u32,
    },
}

impl DestructibleDef {
    pub fn name(&self) -> &str {
        match self {
            DestructibleDef::Bridge { name, .. } | DestructibleDef::Building { name, .. } => name,
        }
    }

    pub fn area(&self) -> CellArea {
        match self {
            DestructibleDef::Bridge { area, .. } | DestructibleDef::Building { area, .. } => *area,
        }
    }

    pub fn hp(&self) -> Scalar {
        match self {
            DestructibleDef::Bridge { hp, .. } | DestructibleDef::Building { hp, .. } => *hp,
        }
    }
}

/// A rectangle of cells: its top-left cell and its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CellArea {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct EntryDef {
    pub name: String,
    /// In meters.
    pub at: Vec2,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AirEntryDef {
    pub name: String,
    /// In meters.
    pub at: Vec2,
}

/// A sector's rally point. It belongs to the sector it lies in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct RallyPointDef {
    pub name: String,
    /// In meters.
    pub at: Vec2,
}

/// A sector's staging point. It belongs to the sector it lies in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct StagingPointDef {
    pub name: String,
    /// In meters.
    pub at: Vec2,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn destructibles_are_tagged_by_kind() {
        let json = r#"{ "kind": "building", "name": "Church", "area": { "x": 1, "y": 2, "width": 3, "height": 4 }, "hp": 800, "capacity": 12 }"#;
        let def: DestructibleDef = serde_json::from_str(json).unwrap();
        assert_eq!(def.name(), "Church");
        assert!(matches!(
            def,
            DestructibleDef::Building { capacity: 12, .. }
        ));
        let back = serde_json::to_value(&def).unwrap();
        assert_eq!(back["kind"], "building");
    }

    #[test]
    fn unknown_fields_and_kinds_are_rejected() {
        let extra = r#"{ "kind": "bridge", "name": "B", "area": { "x": 0, "y": 0, "width": 1, "height": 1 }, "hp": 1, "capacity": 2 }"#;
        assert!(serde_json::from_str::<DestructibleDef>(extra).is_err());
        let kind = r#"{ "kind": "tower", "name": "T", "area": { "x": 0, "y": 0, "width": 1, "height": 1 }, "hp": 1 }"#;
        assert!(serde_json::from_str::<DestructibleDef>(kind).is_err());
    }
}
