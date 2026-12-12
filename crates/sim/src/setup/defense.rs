//! A defense: the zones, squads and structures a prep mission starts with (plan M10,
//! Decision 12). The setup places it before the first tick through the same checks as
//! `deploy` and `build` (`orders::place_defense`), and the sim reports the defense standing
//! when the assault starts in the same format (`mission::report_defense`), so a retry
//! starts from it.

use serde::{Deserialize, Serialize};

use crate::core::grid::Cell;
use crate::core::math::Vec2;
use crate::map::CellArea;
use crate::orders::Command;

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
    /// What a played defense does during the assault. The simulation ignores it: the harness
    /// plays it (`--defense`), so a battle it runs is one somebody fought.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assault: Vec<AssaultOrder>,
}

/// A command `at` seconds after the assault starts, as a command log has it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct AssaultOrder {
    pub at: crate::core::math::Scalar,
    /// `{ "player": 0, "order": { "kind": "recruit", … } }`.
    #[cfg_attr(feature = "schema", schemars(schema_with = "any_command"))]
    pub command: Command,
}

/// A command's schema: the log's format, which the mission schema doesn't spell out.
#[cfg(feature = "schema")]
fn any_command(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({
        "type": "object",
        "required": ["player", "order"]
    })
}

impl Defense {
    /// Whether it places nothing before the assault.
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
    /// An emplaced gun (an AT gun) at a point (m), facing `toward`.
    Emplacement { at: Vec2, toward: Vec2 },
}

/// A structure (an id from `structures.json`): a line between two cells, or a piece with
/// its top-left cell at `at`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum DefenseStructure {
    Line(DefenseLine),
    Piece(DefensePiece),
}

impl DefenseStructure {
    /// The id of the structure.
    pub fn structure(&self) -> &str {
        match self {
            DefenseStructure::Line(l) => &l.structure,
            DefenseStructure::Piece(p) => &p.structure,
        }
    }
}

/// A line (sandbags, a roadblock) from the cell `from` to the cell `to`, at any angle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct DefenseLine {
    pub structure: String,
    pub from: Cell,
    pub to: Cell,
}

/// A fixed shape (a minefield) with its top-left cell at `at`, turned 90° or not. Older
/// defenses wrote lines this way too: along x from `at` (along y when `turned`), `length`
/// cells long (the default without one).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct DefensePiece {
    pub structure: String,
    pub at: Cell,
    #[serde(default)]
    pub turned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<u32>,
}
