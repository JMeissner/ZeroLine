//! The content file formats (`content/units.json`, `content/movement.json`), as read.
//!
//! JSON refers to other definitions by string `id`. `Content::load` validates all of it and
//! turns the ids into index newtypes; nothing here has logic.

use serde::{Deserialize, Serialize};

use crate::core::math::Scalar;
use crate::map::GroundKind;

/// Everything the simulation reads from `content/`. The harness, the determinism script and
/// the client each assemble it from the files: `{ units: units.json, movement: movement.json }`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct ContentDef {
    pub units: Vec<UnitDef>,
    pub movement: MovementDef,
}

/// One kind of squad. Side-neutral: the setup says which side a squad is on. M4 adds
/// weapons and health.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct UnitDef {
    pub id: String,
    pub name: String,
    /// Soldiers (or vehicles) per squad.
    pub squad_size: u32,
    /// Speed on open ground, m/s.
    pub speed: Scalar,
    /// A movement class `id`.
    pub movement: String,
    /// Body radius, m. Used for separation and drawing.
    pub radius: Scalar,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct MovementDef {
    pub classes: Vec<MovementClassDef>,
    pub steering: SteeringDef,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct MovementClassDef {
    pub id: String,
    pub name: String,
    pub cost: GroundCosts,
}

/// A cost per kind of ground. One field per kind, not a map, so a missing kind is a parse
/// error and the TypeScript type is a plain object.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct GroundCosts {
    pub open: Cost,
    pub road: Cost,
    pub forest: Cost,
    pub water: Cost,
    pub ford: Cost,
    pub hill: Cost,
    pub bridge: Cost,
    pub rubble: Cost,
    pub building: Cost,
}

impl GroundCosts {
    pub fn get(&self, kind: GroundKind) -> Cost {
        match kind {
            GroundKind::Open => self.open,
            GroundKind::Road => self.road,
            GroundKind::Forest => self.forest,
            GroundKind::Water => self.water,
            GroundKind::Ford => self.ford,
            GroundKind::Hill => self.hill,
            GroundKind::Bridge => self.bridge,
            GroundKind::Rubble => self.rubble,
            GroundKind::Building => self.building,
        }
    }
}

/// Seconds per meter relative to the unit's open-ground speed (2 = half speed), or the
/// string `"impassable"`. One number drives both the path cost and the speed on that cell.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum Cost {
    Factor(Scalar),
    Impassable(Impassable),
}

/// The `"impassable"` marker in a cost table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum Impassable {
    Impassable,
}

impl Cost {
    pub const IMPASSABLE: Cost = Cost::Impassable(Impassable::Impassable);

    /// The factor, or `None` if impassable.
    pub fn factor(self) -> Option<Scalar> {
        match self {
            Cost::Factor(f) => Some(f),
            Cost::Impassable(_) => None,
        }
    }
}

/// How agents steer and keep apart. The same for every unit.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct SteeringDef {
    /// The fastest an agent turns, rad/s.
    pub turn_rate: Scalar,
    /// Space kept between two bodies, m: agents push apart closer than `rA + rB + gap`.
    pub separation_gap: Scalar,
    /// Push speed (m/s) between two agents at the same spot; falls off linearly to 0.
    pub separation_strength: Scalar,
    /// Distance between soldiers of a squad that has arrived, m. Sets the arrival radius.
    pub spacing: Scalar,
    /// How many cells ahead along the flow field an agent aims, so paths aren't gridded.
    pub lookahead: u32,
    /// Speed of an agent stranded on ground its class can't enter (wading ashore from a
    /// blown bridge), m/s. Never faster than the unit's own speed.
    pub wade_speed: Scalar,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cost_is_a_number_or_impassable() {
        let costs: Vec<Cost> = serde_json::from_str(r#"[1, 2.5, "impassable"]"#).unwrap();
        assert_eq!(
            costs,
            [Cost::Factor(1.0), Cost::Factor(2.5), Cost::IMPASSABLE]
        );
        assert!(serde_json::from_str::<Cost>(r#""blocked""#).is_err());
        assert_eq!(
            serde_json::to_string(&Cost::IMPASSABLE).unwrap(),
            r#""impassable""#
        );
    }

    #[test]
    fn a_cost_table_needs_every_kind() {
        let missing = r#"{ "open": 1, "road": 1, "forest": 1, "water": 1, "ford": 1, "hill": 1, "bridge": 1, "rubble": 1 }"#;
        assert!(serde_json::from_str::<GroundCosts>(missing).is_err());
    }
}
