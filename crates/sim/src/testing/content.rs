//! The shipped content, read, and `TestContent`, a builder for small content defs.

use crate::content::{AbilityDef, CrewDef, DoctrineDef, MobilityDef, RecruitDef};
use crate::content::{
    BehaviorDef, CombatDef, Content, ContentDef, MovementDef, OrdersDef, StepDef, StructureDef,
    TerritoryDef, UnitDef, WeaponDef,
};

/// The shipped content (`content/{units,weapons,movement,combat,behavior,structures,
/// orders,territory,doctrines,abilities}.json`), as read.
pub fn shipped_content_def() -> ContentDef {
    ContentDef {
        units: serde_json::from_str(include_str!("../../../../content/units.json"))
            .expect("units.json parses"),
        weapons: shipped_weapons(),
        movement: shipped_movement(),
        combat: shipped_combat(),
        behavior: shipped_behavior(),
        structures: shipped_structures(),
        orders: shipped_orders(),
        territory: shipped_territory(),
        doctrines: shipped_doctrines(),
        abilities: shipped_abilities(),
        air: shipped_air(),
    }
}

/// `content/air.json`, as read.
pub fn shipped_air() -> crate::content::AirDef {
    serde_json::from_str(include_str!("../../../../content/air.json")).expect("air.json parses")
}

/// `content/doctrines.json`, as read.
pub fn shipped_doctrines() -> Vec<DoctrineDef> {
    serde_json::from_str(include_str!("../../../../content/doctrines.json"))
        .expect("doctrines.json parses")
}

/// `content/abilities.json`, as read.
pub fn shipped_abilities() -> Vec<AbilityDef> {
    serde_json::from_str(include_str!("../../../../content/abilities.json"))
        .expect("abilities.json parses")
}

/// `shipped_abilities` without those that drop a unit `units` doesn't have.
fn abilities_for(units: &[UnitDef]) -> Vec<AbilityDef> {
    let unknown = |s: &StepDef| matches!(s, StepDef::Drop { unit, .. } if !units.iter().any(|u| u.id == *unit));
    let mut abilities = shipped_abilities();
    abilities.retain(|a| !a.steps.iter().any(unknown));
    abilities
}

/// `shipped_doctrines`, calling in nothing `abilities` doesn't have.
fn doctrines_for(abilities: &[AbilityDef]) -> Vec<DoctrineDef> {
    let mut doctrines = shipped_doctrines();
    for d in &mut doctrines {
        let drop = &mut d.support.drop;
        *drop = drop
            .take()
            .filter(|s| abilities.iter().any(|a| a.id == s.ability));
    }
    doctrines
}

/// `content/territory.json`, as read.
pub fn shipped_territory() -> TerritoryDef {
    serde_json::from_str(include_str!("../../../../content/territory.json"))
        .expect("territory.json parses")
}

fn shipped_structures() -> Vec<StructureDef> {
    serde_json::from_str(include_str!("../../../../content/structures.json"))
        .expect("structures.json parses")
}

fn shipped_orders() -> OrdersDef {
    serde_json::from_str(include_str!("../../../../content/orders.json"))
        .expect("orders.json parses")
}

fn shipped_behavior() -> BehaviorDef {
    serde_json::from_str(include_str!("../../../../content/behavior.json"))
        .expect("behavior.json parses")
}

fn shipped_movement() -> MovementDef {
    serde_json::from_str(include_str!("../../../../content/movement.json"))
        .expect("movement.json parses")
}

fn shipped_weapons() -> Vec<WeaponDef> {
    serde_json::from_str(include_str!("../../../../content/weapons.json"))
        .expect("weapons.json parses")
}

fn shipped_combat() -> CombatDef {
    serde_json::from_str(include_str!("../../../../content/combat.json"))
        .expect("combat.json parses")
}

/// The shipped content, loaded.
pub fn shipped_content() -> Content {
    Content::load(&shipped_content_def()).expect("shipped content is valid")
}

/// Builds a `ContentDef` with the shipped movement classes (`foot`, `vehicle`), weapons and
/// combat rules, and the units given: `TestContent::new().unit("soldier", "foot").build()`.
/// Units have 4 soldiers at 2 m/s with a 0.4 m radius, 100 health, no armor, 140 m sight,
/// a rifle, nerve 1, an 8 m cover search, cost 100, and can garrison; tests change what they
/// need on the built def. Without any `unit`, there's one, `soldier`. The structures,
/// abilities (but for a drop of a shipped unit) and order limits are the shipped ones.
pub struct TestContent {
    units: Vec<UnitDef>,
}

impl TestContent {
    pub fn new() -> TestContent {
        TestContent { units: Vec::new() }
    }

    pub fn unit(mut self, id: &str, movement: &str) -> TestContent {
        let mut name = id.replace('_', " ");
        if let Some(first) = name.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        self.units.push(UnitDef {
            id: id.into(),
            name,
            squad_size: 4,
            speed: 2.0,
            movement: movement.into(),
            radius: 0.4,
            health: 100.0,
            armor: 0,
            sight: 140.0,
            weapon: "rifle".into(),
            nerve: 1.0,
            cover: 8.0,
            garrison: true,
            wires: false,
            builds: false,
            mobility: MobilityDef::Mobile,
            crew: CrewDef::All,
            cost: 100,
            recruit: RecruitDef::default(),
            role: String::new(),
            strong: Vec::new(),
            weak: Vec::new(),
        });
        self
    }

    pub fn build(self) -> ContentDef {
        let units = if self.units.is_empty() {
            TestContent::new().unit("soldier", "foot").units
        } else {
            self.units
        };
        let abilities = abilities_for(&units);
        ContentDef {
            doctrines: doctrines_for(&abilities),
            abilities,
            units,
            weapons: shipped_weapons(),
            movement: shipped_movement(),
            combat: shipped_combat(),
            behavior: shipped_behavior(),
            structures: shipped_structures(),
            orders: shipped_orders(),
            territory: shipped_territory(),
            air: shipped_air(),
        }
    }
}
