//! Content: units, weapons, movement classes, combat and behavior rules, structures, order
//! limits, the territory rules, the doctrines and the abilities, validated once at load,
//! read-only afterwards.
//!
//! `ContentDef` is the raw JSON. `Content::load` checks all of it (collecting every
//! problem) and turns string ids into index newtypes assigned in file order.

mod abilities;
mod catalog;
pub mod defs;
mod doctrines;
mod load;
mod territory;

pub use abilities::{Ability, Action, Beat, TargetShape, compile};
pub use catalog::{
    Catalog, CatalogAbility, CatalogClass, CatalogCommandPoints, CatalogMission, CatalogObjective,
    CatalogScore, CatalogSideAbilities, CatalogStructure, CatalogUnit, CatalogWeapon,
    SightGridInfo,
};
pub use defs::{AbilityDef, AbilityLook, ImpactPlace, StepDef, TargetDef};
pub use defs::{
    Accuracy, BehaviorDef, BlastDef, BreakDef, CascadeDef, CombatDef, ContactDef, ContentDef, Cost,
    CoverSearchDef, DemolitionDef, FallBackDef, GroundCosts, HillDef, Impassable, Look, MoraleDef,
    MovementClassDef, MovementDef, OrdersDef, PerGround, Prefers, RoutDef, SteeringDef,
    StructureDef, StructureEffectDef, StructureSize, SuppressionDef, UnitDef, WeaponDef, WireDef,
    ZoneDef,
};
pub use defs::{
    AttackDef, BombardDef, CommitDef, DoctrineDef, PlanDef, ResistanceDef, StagingDef, WeightsDef,
};
pub use defs::{CaptureDef, MomentumDef, SupplyDef, TerritoryDef};
pub use doctrines::{Bombard, DoctrineTuning, Plan, Probing};
pub use load::{ContentProblem, ContentSubject};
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
    pub cost: u32,
}

impl Unit {
    pub fn armored(&self) -> bool {
        self.armor > 0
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
    pub look: Look,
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

/// A validated structure definition.
#[derive(Clone, Debug, PartialEq)]
pub struct StructureKind {
    pub id: String,
    pub name: String,
    pub cost: u32,
    /// Footprint in cells, unturned.
    pub width: u32,
    pub height: u32,
    /// Per kind of ground: whether its cells may stand on it.
    on: [bool; GroundKind::COUNT],
    pub effect: StructureEffect,
}

/// What a structure does, validated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StructureEffect {
    /// Its cells become this ground (`Sandbags`, `Roadblock`). Blasts wear down its `hp`.
    Ground {
        ground: GroundKind,
        hp: Scalar,
    },
    Mines(Mines),
}

/// A minefield's mines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mines {
    pub charges: u32,
    /// Chance per tick that one enemy soldier standing in the field sets one off.
    pub chance: Scalar,
    pub blast: BlastDef,
}

impl StructureKind {
    /// Whether its cells may stand on `kind`.
    pub fn allows(&self, kind: GroundKind) -> bool {
        self.on[kind.index()]
    }

    /// The kinds of ground it may stand on, in `GroundKind` order.
    pub fn allowed(&self) -> impl Iterator<Item = GroundKind> + '_ {
        GroundKind::ALL.into_iter().filter(|k| self.allows(*k))
    }

    /// Its footprint in cells, `(width, height)`, turned 90° or not.
    pub fn size(&self, turned: bool) -> (u32, u32) {
        if turned {
            (self.height, self.width)
        } else {
            (self.width, self.height)
        }
    }

    /// The ground it makes, if it changes the ground.
    pub fn ground(&self) -> Option<GroundKind> {
        match self.effect {
            StructureEffect::Ground { ground, .. } => Some(ground),
            StructureEffect::Mines(_) => None,
        }
    }

    /// Its mines, if it's a minefield.
    pub fn mines(&self) -> Option<&Mines> {
        match &self.effect {
            StructureEffect::Mines(m) => Some(m),
            StructureEffect::Ground { .. } => None,
        }
    }
}

/// The validated combat rules, as tables by ground kind and per-tick rates.
#[derive(Clone, Debug, PartialEq)]
pub struct CombatRules {
    blocks_sight: [bool; GroundKind::COUNT],
    cover: [Scalar; GroundKind::COUNT],
    blast_cover: [Scalar; GroundKind::COUNT],
    pub hill: HillDef,
    pub suppression: SuppressionDef,
    /// Suppression lost per tick.
    pub recovery: Scalar,
    pub moving_accuracy: Scalar,
    pub scan: Duration,
    pub demolition: DemolitionDef,
    pub wire: WireRules,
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
            blocks_sight: GroundKind::ALL.map(|k| def.blocks_sight.get(k)),
            cover: GroundKind::ALL.map(|k| def.cover.get(k)),
            blast_cover: GroundKind::ALL.map(|k| def.blast_cover.get(k)),
            hill: def.hill,
            suppression: def.suppression,
            recovery: def.suppression.recovery * TICK_SECONDS,
            moving_accuracy: def.moving_accuracy,
            scan: Duration(Duration::from_seconds(def.scan_interval).0.max(1)),
            demolition: def.demolition,
            wire: WireRules {
                work: Duration(Duration::from_seconds(def.wire.work).0.max(1)),
                reach: def.wire.reach,
            },
        }
    }

    pub fn blocks_sight(&self, kind: GroundKind) -> bool {
        self.blocks_sight[kind.index()]
    }

    /// Blocking by ground kind, indexed by `GroundKind::index`.
    pub fn sight_blockers(&self) -> &[bool; GroundKind::COUNT] {
        &self.blocks_sight
    }

    pub fn cover(&self, kind: GroundKind) -> Scalar {
        self.cover[kind.index()]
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
    pub fall_back: Scalar,
    pub fall_back_for: Duration,
    pub breaks: Scalar,
    pub rout_for: Duration,
    pub rout_speed: Scalar,
    pub rally: Scalar,
    pub contact_suppression: Scalar,
    pub contact_memory: Duration,
    pub cover_distance: Scalar,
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
            fall_back: def.fall_back.below,
            fall_back_for: Duration::from_seconds(def.fall_back.seconds),
            breaks: def.breaking.below,
            rout_for: Duration::from_seconds(def.rout.seconds),
            rout_speed: def.rout.speed,
            rally: def.rally,
            contact_suppression: def.contact.suppression,
            contact_memory: Duration::from_seconds(def.contact.memory),
            cover_distance: def.cover.distance,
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
