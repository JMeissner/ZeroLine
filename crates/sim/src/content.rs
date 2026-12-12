//! Content: units, weapons, movement classes, combat and behavior rules, structures, order
//! limits, the territory rules, the doctrines and the abilities, validated once at load,
//! read-only afterwards.
//!
//! `ContentDef` is the raw JSON. `Content::load` checks all of it (collecting every
//! problem) and turns string ids into index newtypes assigned in file order.

mod abilities;
mod air;
mod catalog;
pub mod defs;
mod doctrines;
mod guns;
mod load;
mod sight;
mod structures;
mod territory;

pub use abilities::{Ability, Action, Assets, Beat, TargetShape, compile};
pub use air::{AirFire, AirRules, Aircraft, Carrier, Cue, Targets};
pub use catalog::{
    Catalog, CatalogAbility, CatalogAirEntry, CatalogAircraft, CatalogAssets, CatalogCarrier,
    CatalogClass, CatalogMission, CatalogObjective, CatalogScore, CatalogSideAbilities,
    CatalogStructure, CatalogStructureEffect, CatalogUnit, CatalogWeapon, SightGridInfo,
};
pub use defs::{
    AbilityDef, AbilityLook, AmmoDef, ApproachDef, AssetsDef, ImpactPlace, Quarry, ReachDef,
    StepDef, TargetDef,
};
pub use defs::{
    Accuracy, BaseDef, BehaviorDef, BlastDef, BreakDef, BuildDef, Calibre, CascadeDef, ChannelDef,
    CombatDef, ContactDef, ContentDef, Cost, CoverSearchDef, CrewDef, DemolitionDef, FallBackDef,
    GroundCosts, HillDef, Impassable, LineLength, Look, MobilityDef, MoraleDef, MovementClassDef,
    MovementDef, OrdersDef, PerCalibre, PerGround, Picks, Prefers, RecruitDef, RoutDef, SalvoDef,
    Sight, StandDef, SteeringDef, StructureDef, StructureEffectDef, StructureShapeDef, SupportDef,
    SuppressionDef, TrajectoryDef, UnitDef, WeaponBlastDef, WeaponDef, WireDef, ZoneDef,
};
pub use defs::{
    AdaptsDef, AirCareDef, AttackDef, BaitDef, BombardDef, CallInsDef, CommitDef, DoctrineDef,
    DroneDef, DropDef, EscortDef, FitDef, LearnsDef, MethodDef, PushDef, ResistanceDef, StagingDef,
    StrikeAtDef, TargetingDef, TimingDef, TraitsDef, WeightsDef,
};
pub use defs::{
    AirDef, AirFireDef, AircraftDef, AirframeDef, CarrierDef, CrashDef, CuedDef, RadarDef,
    TargetsDef,
};
pub use defs::{CaptureDef, MomentumDef, SupplyDef, TerritoryDef};
pub use doctrines::{
    Adapts, AirCare, Bait, Bombard, CallIns, DoctrineTuning, Drone, Drop, Learns, Method, Probing,
    PushTuning, StrikeAt, Targeting, Timing, Traits,
};
pub use guns::{Crew, Mobility, Salvo, Trajectory, Traverse};
pub use load::{ContentProblem, ContentSubject};
pub use sight::SightRules;
pub use structures::{
    Channel, ClassSet, Mines, Stand, StructureEffect, StructureKind, StructureShape,
};
pub use territory::TerritoryRules;

use crate::core::clock::{Duration, TICK_SECONDS};
use crate::core::ids::{MovementClassId, StructureDefId, UnitDefId, WeaponDefId};
use crate::core::math::Scalar;
use crate::map::GroundKind;

#[derive(Clone, Debug, PartialEq)]
pub struct Content {
    units: Vec<Unit>,
    weapons: Vec<Weapon>,
    classes: Vec<MovementClass>,
    steering: SteeringDef,
    combat: CombatRules,
    behavior: BehaviorRules,
    structures: Vec<StructureKind>,
    orders: OrdersDef,
    territory: TerritoryRules,
    doctrines: Vec<DoctrineTuning>,
    abilities: Vec<Ability>,
    air: AirRules,
    aircraft: Vec<Aircraft>,
}

/// A validated unit definition.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    pub id: String,
    pub name: String,
    pub squad_size: u32,
    /// Speed on open ground, m/s.
    pub speed: Scalar,
    pub movement: MovementClassId,
    /// Body radius, m.
    pub radius: Scalar,
    pub health: Scalar,
    pub armor: u8,
    /// m.
    pub sight: Scalar,
    pub weapon: WeaponDefId,
    /// Morale losses are divided by it.
    pub nerve: Scalar,
    /// How far a soldier looks for cover when his squad stops, m. 0: he doesn't.
    pub cover_search: Scalar,
    /// Whether the squad can be ordered into a building.
    pub garrison: bool,
    /// Whether the squad can wire a bridge.
    pub wires: bool,
    /// Whether the squad can build structures during the assault.
    pub builds: bool,
    /// Whether it moves, or stands where it was placed (an AT gun).
    pub mobility: Mobility,
    /// Who fires its weapon.
    pub crew: Crew,
    pub cost: u32,
    /// From one squad of it bought in the assault to the next (plan M24).
    pub recruit_cooldown: Duration,
    /// The prep card's words: what it's for, good against, beaten by.
    pub role: String,
    pub strong: Vec<String>,
    pub weak: Vec<String>,
}

impl Unit {
    pub fn armored(&self) -> bool {
        self.armor > 0
    }

    /// What one of its soldiers is worth: its cost ÷ its squad size (derived, never stored).
    /// A weapon that `picks` the valuable fires at the squad worth most first.
    #[allow(clippy::cast_precision_loss)] // costs and squad sizes are small
    pub fn value(&self) -> Scalar {
        self.cost as Scalar / self.squad_size.max(1) as Scalar
    }
}

/// A validated weapon, with its times in ticks.
#[derive(Clone, Debug, PartialEq)]
pub struct Weapon {
    pub id: String,
    pub name: String,
    /// m.
    pub range: Scalar,
    pub interval: Duration,
    pub aim: Duration,
    pub accuracy: Accuracy,
    pub damage: Scalar,
    pub penetration: u8,
    pub suppression: Scalar,
    pub prefers: Prefers,
    pub picks: Picks,
    pub calibre: Calibre,
    pub look: Look,
    /// Where its shell bursts, if it does.
    pub blast: Option<WeaponBlastDef>,
    /// How its rounds fly.
    pub trajectory: Trajectory,
    /// How long its soldier stands still setting it up before it fires (0: it needn't).
    pub set_up: Duration,
    /// Its salvo, if it fires in salvos.
    pub salvo: Option<Salvo>,
    /// What it fires at, and how it fires at aircraft (plan M18).
    pub targets: Targets,
}

impl Weapon {
    /// Whether it can hurt `unit` at all.
    pub fn hurts(&self, unit: &Unit) -> bool {
        self.penetration >= unit.armor
    }

    /// Whether `unit` is the kind it picks first.
    pub fn prefers(&self, unit: &Unit) -> bool {
        match self.prefers {
            Prefers::Infantry => !unit.armored(),
            Prefers::Armor => unit.armored(),
        }
    }
}

/// The validated combat rules, as tables by ground kind and per-tick rates.
#[derive(Clone, Debug, PartialEq)]
pub struct CombatRules {
    pub sight: SightRules,
    cover: [[Scalar; GroundKind::COUNT]; Calibre::COUNT],
    blast_cover: [Scalar; GroundKind::COUNT],
    pub hill: HillDef,
    pub suppression: SuppressionDef,
    /// Suppression lost per tick.
    pub recovery: Scalar,
    pub moving_accuracy: Scalar,
    pub scan: Duration,
    /// How long the enemy sees a soldier's spot after he fires.
    pub muzzle_flash: Duration,
    pub demolition: DemolitionDef,
    pub wire: WireRules,
    pub build: BuildDef,
}

/// The validated wiring rules: the work in soldier-ticks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WireRules {
    /// Soldier-ticks of work a bridge takes to wire.
    pub work: Duration,
    /// m.
    pub reach: Scalar,
}

impl CombatRules {
    pub fn new(def: &CombatDef) -> CombatRules {
        CombatRules {
            sight: SightRules::new(def),
            cover: Calibre::ALL.map(|c| GroundKind::ALL.map(|k| def.cover.get(c).get(k))),
            blast_cover: GroundKind::ALL.map(|k| def.blast_cover.get(k)),
            hill: def.hill,
            suppression: def.suppression,
            recovery: def.suppression.recovery * TICK_SECONDS,
            moving_accuracy: def.moving_accuracy,
            scan: Duration(Duration::from_seconds(def.scan_interval).0.max(1)),
            muzzle_flash: Duration(Duration::from_seconds(def.muzzle_flash).0.max(1)),
            demolition: def.demolition,
            wire: WireRules {
                work: Duration(Duration::from_seconds(def.wire.work).0.max(1)),
                reach: def.wire.reach,
            },
            build: def.build,
        }
    }

    /// How much harder a soldier on this ground is to hit with this calibre.
    pub fn cover(&self, kind: GroundKind, calibre: Calibre) -> Scalar {
        self.cover[calibre.index()][kind.index()]
    }

    /// How much less a blast does to a soldier on this ground (0–1).
    pub fn blast_cover(&self, kind: GroundKind) -> Scalar {
        self.blast_cover[kind.index()]
    }

    /// Whether a soldier with this much suppression is pinned (derived, never stored).
    pub fn pinned(&self, suppression: Scalar) -> bool {
        suppression >= self.suppression.pinned
    }
}

/// The validated behavior rules (`behavior.json`), with times in ticks and rates per tick.
#[derive(Clone, Debug, PartialEq)]
pub struct BehaviorRules {
    /// Morale lost when the whole squad is killed (per soldier: ÷ squad size).
    pub casualty: Scalar,
    /// Morale lost per tick at full mean suppression.
    pub suppression: Scalar,
    /// Morale gained per tick while calm.
    pub recovery: Scalar,
    /// Mean suppression below which morale recovers.
    pub calm: Scalar,
    pub garrison: Scalar,
    pub cascade: CascadeDef,
    pub support: SupportDef,
    pub fall_back: Scalar,
    pub fall_back_for: Duration,
    pub breaks: Scalar,
    pub rout_for: Duration,
    pub rout_speed: Scalar,
    pub rally: Scalar,
    pub contact_suppression: Scalar,
    pub contact_memory: Duration,
    pub cover_distance: Scalar,
    /// Out of contact, a soldier steers and picks his stance every this many ticks.
    pub out_of_contact_every: u32,
    /// m beyond the longer reach (sight or range) of two enemy squads that still counts as
    /// contact.
    pub out_of_contact_margin: Scalar,
}

impl BehaviorRules {
    pub fn new(def: &BehaviorDef) -> BehaviorRules {
        BehaviorRules {
            casualty: def.morale.casualty,
            suppression: def.morale.suppression * TICK_SECONDS,
            recovery: def.morale.recovery * TICK_SECONDS,
            calm: def.morale.calm,
            garrison: def.morale.garrison,
            cascade: def.morale.cascade,
            support: def.morale.support,
            fall_back: def.fall_back.below,
            fall_back_for: Duration::from_seconds(def.fall_back.seconds),
            breaks: def.breaking.below,
            rout_for: Duration::from_seconds(def.rout.seconds),
            rout_speed: def.rout.speed,
            rally: def.rally,
            contact_suppression: def.contact.suppression,
            contact_memory: Duration::from_seconds(def.contact.memory),
            cover_distance: def.cover.distance,
            out_of_contact_every: def.out_of_contact.every,
            out_of_contact_margin: def.out_of_contact.margin,
        }
    }
}

/// A validated movement class: a cost factor per kind of ground, `None` where impassable.
#[derive(Clone, Debug, PartialEq)]
pub struct MovementClass {
    pub id: String,
    pub name: String,
    /// The fastest it turns, rad/s.
    pub turn_rate: Scalar,
    /// Below this wanted speed (m/s) it keeps its heading.
    pub hold_speed: Scalar,
    costs: [Option<Scalar>; GroundKind::COUNT],
}

impl MovementClass {
    pub fn new(def: &MovementClassDef) -> MovementClass {
        MovementClass {
            id: def.id.clone(),
            name: def.name.clone(),
            turn_rate: def.turn_rate,
            hold_speed: def.hold_speed,
            costs: GroundKind::ALL.map(|kind| def.cost.get(kind).factor()),
        }
    }

    /// Seconds per meter relative to open ground, or `None` where the class can't go.
    pub fn cost(&self, kind: GroundKind) -> Option<Scalar> {
        self.costs[kind.index()]
    }

    pub fn passable(&self, kind: GroundKind) -> bool {
        self.cost(kind).is_some()
    }
}

impl Content {
    pub fn load(def: &ContentDef) -> Result<Content, Vec<ContentProblem>> {
        load::load(def)
    }

    pub fn unit(&self, id: UnitDefId) -> &Unit {
        &self.units[id.index()]
    }

    /// All units, in file order.
    pub fn units(&self) -> impl Iterator<Item = (UnitDefId, &Unit)> {
        (0u16..).map(UnitDefId).zip(&self.units)
    }

    pub fn unit_id(&self, id: &str) -> Option<UnitDefId> {
        self.units().find(|(_, u)| u.id == id).map(|(i, _)| i)
    }

    pub fn weapon(&self, id: WeaponDefId) -> &Weapon {
        &self.weapons[id.index()]
    }

    /// All weapons, in file order.
    pub fn weapons(&self) -> impl Iterator<Item = (WeaponDefId, &Weapon)> {
        (0u16..).map(WeaponDefId).zip(&self.weapons)
    }

    /// The weapon a unit's soldiers carry.
    pub fn weapon_of(&self, unit: UnitDefId) -> &Weapon {
        self.weapon(self.unit(unit).weapon)
    }

    pub fn combat(&self) -> &CombatRules {
        &self.combat
    }

    pub fn class(&self, id: MovementClassId) -> &MovementClass {
        &self.classes[id.index()]
    }

    /// All movement classes, in file order.
    pub fn classes(&self) -> impl Iterator<Item = (MovementClassId, &MovementClass)> {
        (0u8..).map(MovementClassId).zip(&self.classes)
    }

    /// The movement class of a unit.
    pub fn class_of(&self, unit: UnitDefId) -> &MovementClass {
        self.class(self.unit(unit).movement)
    }

    pub fn steering(&self) -> &SteeringDef {
        &self.steering
    }

    pub fn behavior(&self) -> &BehaviorRules {
        &self.behavior
    }

    pub fn structure(&self, id: StructureDefId) -> &StructureKind {
        &self.structures[id.index()]
    }

    /// All structures, in file order.
    pub fn structures(&self) -> impl Iterator<Item = (StructureDefId, &StructureKind)> {
        (0u16..).map(StructureDefId).zip(&self.structures)
    }

    pub fn structure_id(&self, id: &str) -> Option<StructureDefId> {
        self.structures().find(|(_, s)| s.id == id).map(|(i, _)| i)
    }

    /// The limits of the player's orders.
    pub fn orders(&self) -> &OrdersDef {
        &self.orders
    }

    /// How sectors are taken, supply and momentum.
    pub fn territory(&self) -> &TerritoryRules {
        &self.territory
    }

    /// Replaces the territory rules (tests that tune them).
    #[cfg(test)]
    pub fn set_territory(&mut self, rules: TerritoryRules) {
        self.territory = rules;
    }

    /// The largest body radius of any unit. Sizes the spatial hash and separation queries.
    pub fn max_radius(&self) -> Scalar {
        self.units.iter().map(|u| u.radius).fold(0.0, Scalar::max)
    }

    /// How far apart a unit's soldiers stand when the squad has arrived: the content's
    /// spacing, or more for bodies too wide for it. Sizes the arrival radius (`Arrivals`).
    pub fn spacing_of(&self, unit: UnitDefId) -> Scalar {
        let u = self.unit(unit);
        self.steering
            .spacing
            .max(2.0 * u.radius + self.steering.separation_gap)
    }
}
