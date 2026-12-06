//! A defense: the zones, squads and structures a prep mission starts with (plan M10,
//! Decision 12). The setup places it before the first tick through the same checks as
//! `deploy` and `build` (`orders::place_defense`), and the sim reports the defense standing
//! when the assault starts in the same format (`mission::report_defense`), so a retry
//! starts from it.

use serde::{Deserialize, Serialize};

use crate::core::grid::Cell;
use crate::core::math::Vec2;
use crate::map::CellArea;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Defense {
    #[serde(default)]
    pub zones: Vec<DefenseZone>,
    #[serde(default)]
    pub squads: Vec<DefenseSquad>,
    #[serde(default)]
    pub structures: Vec<DefenseStructure>,
}

impl Defense {
    pub fn is_empty(&self) -> bool {
        self.zones.is_empty() && self.squads.is_empty() && self.structures.is_empty()
    }
}

/// A zone, drawn for the player's side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct DefenseZone {
    pub area: CellArea,
}

/// A squad of `unit` (an id from `units.json`) and where it's sent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct DefenseSquad {
    pub unit: String,
    pub to: DefensePlace,
}

/// Where a defense squad goes: its order, with names for what the map names.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum DefensePlace {
    /// The defense's zone with this index.
    Zone { zone: u32 },
    /// Into the building with this name.
    Building { building: String },
    /// Advance to a point (m).
    Point { at: Vec2 },
    /// Assault to a point (m).
    Assault { at: Vec2 },
    /// Wire the bridge with this name.
    Wire { bridge: String },
}

/// A structure (an id from `structures.json`) with its top-left cell at `at`; a line
/// `length` cells long (its default without one).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct DefenseStructure {
    pub structure: String,
    pub at: Cell,
    #[serde(default)]
    pub turned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<u32>,
}
