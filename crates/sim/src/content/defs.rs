//! The content file formats (`content/units.json`, `weapons.json`, `movement.json`,
//! `combat.json`, `behavior.json`, `structures.json`, `orders.json`, `territory.json`,
//! `doctrines.json`, `abilities.json`, `air.json`), as read.
//!
//! JSON refers to other definitions by string `id`. `Content::load` validates all of it and
//! turns the ids into index newtypes; nothing here has logic.

mod abilities;
mod air;
mod behavior;
mod doctrines;
mod guns;
mod structures;
mod territory;

pub use abilities::{
    AbilityDef, AbilityLook, AmmoDef, ApproachDef, AssetsDef, ImpactPlace, Quarry, ReachDef,
    StepDef, TargetDef,
};
pub use air::{
    AirDef, AirFireDef, AircraftDef, AirframeDef, CarrierDef, CrashDef, CuedDef, RadarDef,
    TargetsDef,
};
pub use behavior::{
    BehaviorDef, BreakDef, CascadeDef, ContactDef, CoverSearchDef, FallBackDef, MoraleDef,
    OutOfContactDef, RoutDef, SupportDef,
};
pub use doctrines::{
    AdaptsDef, AirCareDef, AttackDef, BaitDef, BombardDef, CallInsDef, CommitDef, DoctrineDef,
    DroneDef, DropDef, EscortDef, FireSupportDef, FitDef, LearnsDef, MethodDef, PushDef,
    ResistanceDef, StagingDef, StrikeAtDef, TargetingDef, TimingDef, TraitsDef, WeightsDef,
};
pub use guns::{CrewDef, MobilityDef, TrajectoryDef};
pub use structures::{
    BaseDef, BlastDef, ChannelDef, LineLength, OrdersDef, StandDef, StructureDef,
    StructureEffectDef, StructureShapeDef, ZoneDef,
};
pub use territory::{CaptureDef, MomentumDef, SupplyDef, TerritoryDef};

use serde::{Deserialize, Serialize};

use crate::core::math::Scalar;
use crate::map::GroundKind;

/// Everything the simulation reads from `content/`. The harness, the determinism script and
/// the client each assemble it from the files:
/// `{ units: units.json, weapons: weapons.json, movement: movement.json, combat: combat.json,
/// behavior: behavior.json, structures: structures.json, orders: orders.json,
/// territory: territory.json, doctrines: doctrines.json, abilities: abilities.json,
/// air: air.json }`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct ContentDef {
    pub units: Vec<UnitDef>,
    pub weapons: Vec<WeaponDef>,
    pub movement: MovementDef,
    pub combat: CombatDef,
    pub behavior: BehaviorDef,
    pub structures: Vec<StructureDef>,
    pub orders: OrdersDef,
    pub territory: TerritoryDef,
    pub doctrines: Vec<DoctrineDef>,
    pub abilities: Vec<AbilityDef>,
    pub air: AirDef,
}

/// One kind of squad. Side-neutral: the setup says which side a squad is on.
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
    /// Hit points of one soldier (or vehicle).
    pub health: Scalar,
    /// 0 soft (infantry), 1 light armor. A weapon hurts it only with `penetration ≥ armor`.
    pub armor: u8,
    /// How far the squad sees, m.
    pub sight: Scalar,
    /// A weapon `id`. Every soldier of the squad carries it.
    pub weapon: String,
    /// How well the squad takes losses and fire: morale losses are divided by it.
    pub nerve: Scalar,
    /// How far a soldier looks for a spot with cover when his squad stops, m (0: never).
    pub cover: Scalar,
    /// Whether the squad can be ordered into a building.
    pub garrison: bool,
    /// Whether the squad can wire a bridge for demolition (engineers).
    #[serde(default)]
    pub wires: bool,
    /// Whether the squad can build structures during the assault (engineers).
    #[serde(default)]
    pub builds: bool,
    /// Whether it moves, or is placed facing a way and stays (an AT gun).
    #[serde(default, skip_serializing_if = "MobilityDef::is_mobile")]
    pub mobility: MobilityDef,
    /// Who fires its weapon: every soldier, or a few guns that the rest serve (a mortar).
    #[serde(default, skip_serializing_if = "CrewDef::is_all")]
    pub crew: CrewDef,
    /// What one squad costs: from the budget in prep, in Supplies during the assault.
    pub cost: u32,
    /// How it's bought during the assault (plan M24).
    #[serde(default, skip_serializing_if = "RecruitDef::is_default")]
    pub recruit: RecruitDef,
    /// What it's for, in one short sentence (the prep card). The simulation doesn't read it.
    #[serde(default)]
    pub role: String,
    /// What it's good against, a few words each (the prep card).
    #[serde(default)]
    pub strong: Vec<String>,
    /// What beats it, a few words each (the prep card).
    #[serde(default)]
    pub weak: Vec<String>,
}

/// How a unit is bought during the assault.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct RecruitDef {
    /// Seconds from one squad bought to the next of the same unit (0: none).
    pub cooldown: Scalar,
}

impl RecruitDef {
    #[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if takes a reference
    fn is_default(&self) -> bool {
        *self == RecruitDef::default()
    }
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
    /// The fastest the class turns, rad/s.
    pub turn_rate: Scalar,
    /// Wanting to move slower than this (m/s), it keeps its heading and creeps along what
    /// it wants: a vehicle easing into its slot doesn't pivot. 0 for foot.
    pub hold_speed: Scalar,
    pub cost: GroundCosts,
}

/// One value per kind of ground. One field per kind, not a map, so a missing kind is a parse
/// error and the TypeScript type is a plain object.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct PerGround<T> {
    pub open: T,
    pub road: T,
    pub forest: T,
    pub water: T,
    pub ford: T,
    pub hill: T,
    pub bridge: T,
    pub rubble: T,
    pub building: T,
    pub sandbags: T,
    pub roadblock: T,
    pub trench: T,
    pub post: T,
    pub teeth: T,
    /// Named as the ground is everywhere else (`"barbed_wire"`), not camel-cased.
    #[serde(rename = "barbed_wire")]
    pub barbed_wire: T,
}

/// A movement cost per kind of ground.
#[cfg_attr(feature = "ts", tsify::declare)]
pub type GroundCosts = PerGround<Cost>;

impl<T: Copy> PerGround<T> {
    pub fn get(&self, kind: GroundKind) -> T {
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
            GroundKind::Sandbags => self.sandbags,
            GroundKind::Roadblock => self.roadblock,
            GroundKind::Trench => self.trench,
            GroundKind::Post => self.post,
            GroundKind::Teeth => self.teeth,
            GroundKind::BarbedWire => self.barbed_wire,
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

/// How agents steer and keep apart. The same for every unit (turning is per movement class).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct SteeringDef {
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

/// A weapon. Units refer to it by `id`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct WeaponDef {
    pub id: String,
    pub name: String,
    /// The farthest it can hit, m.
    pub range: Scalar,
    /// Seconds between shots.
    pub interval: Scalar,
    /// Seconds before the first shot at a new target.
    pub aim: Scalar,
    pub accuracy: Accuracy,
    /// Damage of one hit.
    pub damage: Scalar,
    /// The heaviest armor it hurts (see `UnitDef::armor`).
    pub penetration: u8,
    /// Suppression one shot adds to its target, hit or miss (0–1).
    pub suppression: Scalar,
    /// What it picks first when it has a choice.
    pub prefers: Prefers,
    /// Among the squads of the kind it prefers, which it fires at first (the nearest when
    /// left out).
    #[serde(default)]
    pub picks: Picks,
    /// What its rounds are, which sets the cover its target gets (`combat.json`'s `cover`).
    pub calibre: Calibre,
    /// How the client draws its shots. The simulation doesn't read it.
    pub look: Look,
    /// A shell that bursts where it lands (a tank's gun): at its target on a hit, somewhere
    /// within `scatter` m of it on a miss. Without it, a shot hits only its target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blast: Option<WeaponBlastDef>,
    /// How its rounds fly: straight, or lobbed over cover (a mortar).
    #[serde(default, skip_serializing_if = "TrajectoryDef::is_direct")]
    pub trajectory: TrajectoryDef,
    /// Seconds its soldier stands still setting it up before it fires (a mortar); moving
    /// packs it up again. 0 (the default): it fires as it is.
    #[serde(default, rename = "setUp", skip_serializing_if = "is_zero")]
    pub set_up: Scalar,
    /// Fires in salvos (a rocket truck): `rounds` shots `interval` apart, then `reload`
    /// seconds before the next salvo. Without it, every shot is `interval` after the last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub salvo: Option<SalvoDef>,
    /// What it fires at: the ground (the default), aircraft, or both (plan M18).
    #[serde(default, skip_serializing_if = "TargetsDef::is_ground")]
    pub targets: TargetsDef,
    /// How it fires at aircraft: required when it `targets` the air, refused otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub air: Option<AirFireDef>,
}

/// A weapon's salvo: how many rounds, and the seconds it takes to reload after the last.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct SalvoDef {
    pub rounds: u32,
    pub reload: Scalar,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if takes a reference
fn is_zero(v: &Scalar) -> bool {
    *v == 0.0
}

/// Where a weapon's shell bursts and what the burst does: an `Explosion` like an impact's,
/// on everyone near, friend or foe. It wears down no structure: shells burst after
/// `map::demolish` in the tick.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct WeaponBlastDef {
    /// m.
    pub radius: Scalar,
    pub damage: Scalar,
    pub suppression: Scalar,
    /// How far from its target a missed shell lands at most, m.
    pub scatter: Scalar,
}

/// Which of the squads it may fire at a weapon picks first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum Picks {
    /// The nearest.
    #[default]
    Nearest,
    /// The one worth most per soldier (its unit's cost ÷ squad size), then the nearest: a
    /// sniper picks off MG and AT teams before riflemen.
    Valuable,
}

/// Hit chance at point-blank range and at the weapon's full range; linear in between.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Accuracy {
    pub near: Scalar,
    pub far: Scalar,
}

/// How far one sees through a kind of ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum Sight {
    /// Nothing in the way.
    Clear,
    /// Seen and shot through out to the combat rules' `shortSight`, not farther (trees).
    Short,
    /// Nobody sees or shoots through it (walls).
    Blocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum Prefers {
    /// Soft targets (armor 0).
    Infantry,
    /// Armored targets (armor > 0).
    Armor,
}

/// What a weapon fires. Cover stops each differently: a trench stops rifle rounds, not shells.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum Calibre {
    /// Rifles, carbines, submachine guns, machine guns.
    Small,
    /// Heavy machine guns, sniper rifles.
    Heavy,
    /// Cannon shells and rockets.
    Explosive,
}

impl Calibre {
    pub const COUNT: usize = 3;
    pub const ALL: [Calibre; Calibre::COUNT] = [Calibre::Small, Calibre::Heavy, Calibre::Explosive];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Calibre::Small => "small",
            Calibre::Heavy => "heavy",
            Calibre::Explosive => "explosive",
        }
    }
}

/// One value per calibre.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct PerCalibre<T> {
    pub small: T,
    pub heavy: T,
    pub explosive: T,
}

impl<T: Copy> PerCalibre<T> {
    pub fn get(&self, calibre: Calibre) -> T {
        match calibre {
            Calibre::Small => self.small,
            Calibre::Heavy => self.heavy,
            Calibre::Explosive => self.explosive,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum Look {
    Bullet,
    Rocket,
    Shell,
    /// A mortar's shell, high on an arc for its whole flight.
    Lob,
    /// Tracers and flak bursts at an aircraft.
    Flak,
    /// A missile on a smoke trail up to an aircraft.
    Missile,
}

/// How seeing and fighting work: the same for every unit (`content/combat.json`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CombatDef {
    /// How far one sees (and shoots) through each kind of ground.
    pub sight: PerGround<Sight>,
    /// How far one sees and shoots through `short` ground (trees), m: two soldiers this
    /// close see each other through it, farther apart they don't.
    pub short_sight: Scalar,
    /// How far into `short` ground (trees) one sees out from, m: a soldier this near the
    /// edge of a wood sees across the open at full range, while the open sees only its
    /// tree line. At most half the short sight.
    pub see_out: Scalar,
    /// Seconds the enemy sees a soldier's spot after he fires.
    pub muzzle_flash: Scalar,
    /// How much a soldier standing on it is harder to hit, by the calibre fired at him:
    /// 0.35 = 35 % fewer hits. Negative is exposed (a ford).
    pub cover: PerCalibre<PerGround<Scalar>>,
    /// How much less a blast does to a soldier standing on it (damage and suppression):
    /// 0.7 = 70 % less. The walls of a building shield its garrison.
    pub blast_cover: PerGround<Scalar>,
    pub hill: HillDef,
    pub suppression: SuppressionDef,
    /// Hit chance factor for a soldier who fires while moving.
    pub moving_accuracy: Scalar,
    /// Seconds between a squad's searches for targets.
    pub scan_interval: Scalar,
    pub demolition: DemolitionDef,
    pub wire: WireDef,
    pub build: BuildDef,
}

/// How engineers wire a bridge: the work it takes, and how close a soldier must stand.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct WireDef {
    /// Engineer-seconds: one soldier working for one second adds 1.
    pub work: Scalar,
    /// How close to the bridge a soldier must stand to work on it, m.
    pub reach: Scalar,
}

/// How engineers build during the assault.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct BuildDef {
    /// How close to the cell being built a soldier must stand to work on it, m.
    pub reach: Scalar,
}

/// Bonuses for standing on a hill.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct HillDef {
    /// Sight factor.
    pub sight: Scalar,
    /// Weapon range factor.
    pub range: Scalar,
}

/// What suppression (0–1) does to a soldier.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct SuppressionDef {
    /// How fast it wears off, per second.
    pub recovery: Scalar,
    /// Hit chance × (1 − accuracy × suppression).
    pub accuracy: Scalar,
    /// Time between shots × (1 + fireRate × suppression).
    pub fire_rate: Scalar,
    /// Speed × (1 − speed × suppression).
    pub speed: Scalar,
    /// From here a soldier is drawn as suppressed (visual only).
    pub suppressed: Scalar,
    /// From here a soldier is pinned: he keeps his head down, doesn't move or start a shot,
    /// and is harder to hit.
    pub pinned: Scalar,
    /// The cover a pinned soldier adds to his ground's.
    pub prone_cover: Scalar,
}

/// The blast of a demolished bridge or building.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct DemolitionDef {
    pub damage: Scalar,
    pub suppression: Scalar,
    /// How far beyond the destructible's area it reaches, m.
    pub margin: Scalar,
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
        let missing = r#"{ "open": 1, "road": 1, "forest": 1, "water": 1, "ford": 1, "hill": 1, "bridge": 1, "rubble": 1, "building": 1, "sandbags": 1 }"#;
        assert!(serde_json::from_str::<GroundCosts>(missing).is_err());
    }
}
