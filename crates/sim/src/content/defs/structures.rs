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
    /// Its footprint in cells, unturned (a turned one swaps width and height).
    pub shape: StructureShapeDef,
    /// The kinds of ground every one of its cells may stand on (`"open"`, `"bridge"`, …).
    pub on: Vec<String>,
    pub effect: StructureEffectDef,
    /// What it's for, in one short sentence (the prep card). The simulation doesn't read it.
    #[serde(default)]
    pub role: String,
}

/// A structure's footprint in cells, unturned (a turned one swaps width and height).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum StructureShapeDef {
    /// Always this size (a minefield).
    Fixed { width: u32, height: u32 },
    /// A line `thickness` cells thick, as long as the player drags it (sandbags, a
    /// roadblock); unturned it runs along x. It stands as pieces of `length.default` cells.
    Line { thickness: u32, length: LineLength },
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
    /// Its cells become this kind of ground (`"sandbags"`, `"roadblock"`): movement cost,
    /// cover and sight follow the ground tables. Blasts (an impact's `structureDamage`)
    /// wear down its `hp`; at 0 it's gone and the ground under it comes back.
    Ground { ground: String, hp: Scalar },
    /// Mines that go off under enemy soldiers.
    Mines {
        /// How many mines the field holds.
        charges: u32,
        /// Chance per second that one enemy soldier standing in it sets one off.
        chance: Scalar,
        blast: BlastDef,
    },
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
