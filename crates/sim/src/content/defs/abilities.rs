//! `content/abilities.json`: what a side can call in during the assault (plan M9,
//! Decision 3). An ability is a cost, a cooldown, a target shape and a list of steps built
//! from four primitives; `Content::load` compiles the steps into a timeline.

use serde::{Deserialize, Serialize};

use crate::core::math::Scalar;

/// One ability. Side-neutral: the mission says which side may use it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AbilityDef {
    pub id: String,
    pub name: String,
    /// Command points per use.
    pub cost: u32,
    /// Seconds from one use to the next.
    pub cooldown: Scalar,
    pub target: TargetDef,
    /// How the client draws it. The simulation doesn't read it.
    pub look: AbilityLook,
    /// What happens after the cast, in order.
    pub steps: Vec<StepDef>,
}

/// How an ability is aimed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum TargetDef {
    /// A point, and the disc of `radius` m around it.
    Area { radius: Scalar },
    /// A start and a heading: a corridor `length` m long and `width` m wide. The length is
    /// the ability's, not the drag's.
    Line { length: Scalar, width: Scalar },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum AbilityLook {
    Shells,
    Bombs,
    Drone,
}

/// One step of an ability: a primitive.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum StepDef {
    /// Wait before the next step, s.
    Delay { seconds: Scalar },
    /// `step`, `count` times, `interval` s apart. The steps after it start `count ×
    /// interval` after its first. A repeat can't hold a repeat.
    Repeat {
        count: u32,
        interval: Scalar,
        step: Box<StepDef>,
    },
    /// A blast: every soldier within `radius` m takes `damage` and `suppression` (less in
    /// a building: `combat.json`'s `blastCover`), and every building, sandbag position and
    /// roadblock it touches takes `structureDamage` off its hit points.
    Impact {
        place: ImpactPlace,
        radius: Scalar,
        damage: Scalar,
        suppression: Scalar,
        #[serde(rename = "structureDamage")]
        structure_damage: Scalar,
    },
    /// The caster's side sees everything within `radius` m of the target for `seconds`.
    Reveal { radius: Scalar, seconds: Scalar },
}

/// Where an impact lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum ImpactPlace {
    /// Anywhere on the target, uniformly (the disc; a line's corridor).
    Scatter,
    /// Evenly along a line target: the *i*-th of a repeat's `count`. Line targets only.
    Along,
    /// The target point, or the line's middle.
    Center,
}
