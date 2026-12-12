//! `content/structures.json` (what the player can build in prep) and `content/orders.json`
//! (the limits of the player's orders).

use serde::{Deserialize, Serialize};

use crate::core::math::Scalar;

/// A kind of structure. Side-neutral: the player who builds it owns it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct StructureDef {
    pub id: String,
    pub name: String,
    /// What it costs in prep: per piece for a fixed shape, per cell of length for a line.
    pub cost: u32,
    /// Its footprint: a fixed size (unturned; a turned one swaps width and height), or a line.
    pub shape: StructureShapeDef,
    /// The kinds of ground every one of its cells may stand on (`"open"`, `"bridge"`, …).
    pub on: Vec<String>,
    pub effect: StructureEffectDef,
    /// What it's for, in one short sentence (the prep card). The simulation doesn't read it.
    #[serde(default)]
    pub role: String,
    /// What engineers put into each of its cells to build it during the assault,
    /// soldier-seconds (6 engineers build a cell of 30 in 5 s). Without it, it can't be built
    /// then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work: Option<Scalar>,
    /// How far it sees, m, for the side that built it, once it stands: an observation post.
    /// Without it, it sees nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sight: Option<Scalar>,
    /// Its air search radar, once it stands (plan M19); without it, it tracks nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radar: Option<crate::content::defs::RadarDef>,
    /// What kind of base it is, if its side's reinforcements come from it (plan M24).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<BaseDef>,
}

/// A kind of base: where a side's squads bought in the assault appear.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum BaseDef {
    /// The command post: placed by the mission, never for sale; losing it loses the mission.
    Command,
}

/// A structure's footprint in cells, unturned (a turned one swaps width and height).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum StructureShapeDef {
    /// Always this size (a minefield).
    Fixed { width: u32, height: u32 },
    /// A line one cell thick, drawn between two cells at any angle (sandbags, a roadblock).
    /// It stands as pieces of `length.default` cells.
    Line { length: LineLength },
}

/// How long a line may be, in cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct LineLength {
    pub min: u32,
    /// A click's length, and the length of each piece it stands as.
    pub default: u32,
    pub max: u32,
}

/// What a structure does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum StructureEffectDef {
    /// Its cells become this kind of ground (`"sandbags"`, `"roadblock"`, `"trench"`):
    /// movement cost, cover and sight follow the ground tables. Blasts (an impact's
    /// `structureDamage`) wear down its `hp`; at 0 it's gone and the ground under it comes
    /// back. With a `channel`, a blast that lands on it runs along it (a trench).
    Ground {
        ground: String,
        hp: Scalar,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        channel: Option<ChannelDef>,
        /// Where a soldier taking cover in it stands: in its cells (a trench, the default),
        /// or behind its line (sandbags).
        #[serde(default, skip_serializing_if = "StandDef::is_in")]
        stand: StandDef,
        /// The movement classes (`movement.json`) that flatten it by driving over it:
        /// `["vehicle"]` for barbed wire. A piece a soldier of one of them stands on is gone.
        #[serde(rename = "crushedBy", default, skip_serializing_if = "Vec::is_empty")]
        crushed_by: Vec<String>,
    },
    /// Mines that go off under enemy soldiers.
    Mines {
        /// How many mines the field holds.
        charges: u32,
        /// Chance per second that one enemy soldier standing in it sets one off.
        chance: Scalar,
        /// The movement classes (`movement.json`) that set its mines off: `["vehicle"]` for
        /// anti-tank mines, which infantry walk over.
        #[serde(rename = "triggeredBy")]
        triggered_by: Vec<String>,
        blast: BlastDef,
    },
}

/// Where a soldier taking cover in a structure stands, one to a cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum StandDef {
    /// In the middle of its cell (a trench).
    #[default]
    In,
    /// Behind its line, on the side of his own home: `distance` m from the line's middle
    /// (sandbags).
    Behind { distance: Scalar },
}

impl StandDef {
    pub fn is_in(&self) -> bool {
        matches!(self, StandDef::In)
    }
}

/// How a blast that lands in a line structure runs along it: down the line to both ends and
/// on into the next line of its kind joined to an end, unless the line turns there by more than
/// `turn`, weaker the farther it gets.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct ChannelDef {
    /// How far the blast runs, m.
    pub reach: Scalar,
    /// The share of the blast's damage and suppression that enters the line, falling to 0 at
    /// `reach`.
    pub carry: Scalar,
    /// The sharpest turn at a joint it runs on through, degrees. A sharper one stops it.
    pub turn: Scalar,
}

/// One mine going off.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct BlastDef {
    /// m.
    pub radius: Scalar,
    pub damage: Scalar,
    pub suppression: Scalar,
}

/// The limits of the player's orders.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct OrdersDef {
    pub zone: ZoneDef,
}

/// How big a zone may be.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct ZoneDef {
    /// The shortest a side may be, m.
    pub min_side: Scalar,
    /// The longest a side may be, m.
    pub max_side: Scalar,
}
