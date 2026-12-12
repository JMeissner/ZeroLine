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
    /// The buildings it's cast from (plan M15, Decision 2). Without them it can be cast
    /// any time its cooldown allows; with them `cooldown` is each asset's reload.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assets: Option<AssetsDef>,
    /// Where its shells, drone or plane come from (plan M15, Decision 6).
    #[serde(default, skip_serializing_if = "ApproachDef::is_none")]
    pub approach: ApproachDef,
    /// The aircraft that fly it (plan M18): AA can shoot them down, and a downed one's
    /// impacts don't happen. Without one nothing flies that AA could hit (shells).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carrier: Option<crate::content::defs::CarrierDef>,
}

/// The structures an ability is cast from, how far they reach and how often each fires.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AssetsDef {
    /// Structure ids (`structures.json`): one standing structure is one asset.
    pub structures: Vec<String>,
    #[serde(default)]
    pub reach: ReachDef,
    #[serde(default)]
    pub ammo: AmmoDef,
}

/// How far an asset reaches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum ReachDef {
    /// Anywhere on the map.
    #[default]
    Anywhere,
    /// A target point within `range` m of the asset's middle.
    Within { range: Scalar },
}

/// How many casts each asset has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum AmmoDef {
    #[default]
    Unlimited,
    /// `count` casts, then it's empty.
    Rounds { count: u32 },
}

/// Where a strike comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum ApproachDef {
    /// From overhead: nowhere in particular.
    #[default]
    None,
    /// From the asset that fired it (the gun, the drone station).
    Asset,
    /// A plane from the side's air entry nearest the run's start, at `speed` m/s: its first
    /// beat comes when it's there.
    AirEntry { speed: Scalar },
    /// A helicopter that takes off from the asset and flies at `speed` m/s (plan M22): its
    /// beats count from when it's there.
    Takeoff { speed: Scalar },
}

impl ApproachDef {
    pub fn is_none(&self) -> bool {
        *self == ApproachDef::None
    }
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
    /// An own squad, and the spot to fly it to (plan M22). The squad must still be within
    /// `radius` m of where it was picked when the helicopter is ready to go.
    Lift { radius: Scalar },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum AbilityLook {
    Shells,
    Bombs,
    Drone,
    /// Rockets from attack planes (plan M20).
    Rockets,
    /// A cruise missile: the missile itself is the aircraft (plan M20).
    Missile,
    /// An AWACS circling high over a front (plan M21).
    Awacs,
    /// A radar sweep for vehicles: nothing flies (plan M21).
    Sweep,
    /// A loitering munition that circles, then dives (plan M21).
    Loiter,
    /// Fighters patrolling over an area (plan M21).
    Fighters,
    /// A gunship hovering at an area's edge, firing into it (plan M22).
    Gunship,
    /// A transport helicopter flying a squad from one spot to another (plan M22).
    Airlift,
    /// Paratroopers dropped over an area (plan M22).
    Paratroopers,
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
        /// What `largest` picks from (plan M20): anything, or vehicles only.
        #[serde(default, skip_serializing_if = "Quarry::is_any")]
        #[cfg_attr(feature = "ts", tsify(optional))]
        only: Quarry,
        /// Each impact lands uniformly within this many m of its place (plan M20); 0: on it.
        #[serde(default, skip_serializing_if = "is_zero")]
        #[cfg_attr(feature = "ts", tsify(optional))]
        spread: Scalar,
        radius: Scalar,
        damage: Scalar,
        suppression: Scalar,
        #[serde(rename = "structureDamage")]
        structure_damage: Scalar,
    },
    /// The caster's side sees everything within `radius` m of the target for `seconds`, or
    /// with `only: "vehicles"` the enemy vehicles there (plan M21), not the ground between.
    Reveal {
        radius: Scalar,
        seconds: Scalar,
        #[serde(default, skip_serializing_if = "Quarry::is_any")]
        #[cfg_attr(feature = "ts", tsify(optional))]
        only: Quarry,
    },
    /// The carriers keep station over the target for `seconds`, each firing its own weapon:
    /// one that reaches the air at the enemy aircraft over the target's area (plan M21), one
    /// that fires at the ground at the enemy its side sees there (plan M22). Needs an armed
    /// carrier.
    Patrol { seconds: Scalar },
    /// The carrier circles over the target until it finds an enemy vehicle there, then dives
    /// on it (plan M21): the steps after it count from the dive's end. With none found in
    /// `seconds` it flies home and they don't happen. One per ability, not in a repeat.
    Loiter { seconds: Scalar },
    /// The helicopter is on the ground at the squad of a `lift` for `seconds`, then leaves
    /// with it (plan M22). The steps after it also wait for the flight to the spot.
    Pickup { seconds: Scalar },
    /// The helicopter is on the ground at the spot of a `lift` for `seconds`, then the squad
    /// is out (plan M22).
    SetDown { seconds: Scalar },
    /// The carrier drops a squad of `unit` (or of the one the mission names for its side) over
    /// the area (plan M22): `seconds` later it lands, scattered over it.
    Drop { unit: String, seconds: Scalar },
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
    /// What the side sees in the zone when it lands (plan M20): its heaviest vehicle, else
    /// its densest group of soldiers, else the zone's center. Area targets only.
    Largest,
    /// On the vehicle its loiter dove on, where it is now (plan M21). After a loiter only.
    Dive,
}

/// What a `largest` impact picks from (plan M20), or what a reveal shows (plan M21).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum Quarry {
    /// The heaviest vehicle, else the densest group of soldiers; a reveal: everything.
    #[default]
    Any,
    /// The heaviest vehicle, else the zone's center (the guided bomb); a reveal: the enemy
    /// vehicles only (the armor radar sweep).
    Vehicles,
}

impl Quarry {
    pub fn is_any(&self) -> bool {
        *self == Quarry::Any
    }
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if takes a reference
fn is_zero(v: &Scalar) -> bool {
    *v == 0.0
}
