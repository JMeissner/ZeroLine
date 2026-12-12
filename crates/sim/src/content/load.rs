//! Every check of a `ContentDef`, in one place. Problems are collected, not returned at the
//! first one, and each names what it's about.

use std::fmt;

mod abilities;
mod air;
mod behavior;
mod combat;
mod doctrines;
mod helicopters;
mod structures;
mod territory;
#[cfg(test)]
mod tests;

use crate::content::defs::{ContentDef, Cost, MovementClassDef, SteeringDef};
use crate::content::defs::{CrewDef, MobilityDef};
use crate::content::{
    BehaviorRules, CombatRules, Content, Crew, Mobility, MovementClass, TerritoryRules, Unit,
};
use crate::core::clock::Duration;
use crate::core::ids::{MovementClassId, WeaponDefId};
use crate::core::math::Scalar;
use crate::map::GroundKind;

const SQUAD_SIZE: (u32, u32) = (1, 50);
const RADIUS: (Scalar, Scalar) = (0.1, 5.0);
const COST: (Scalar, Scalar) = (0.25, 10.0);
const LOOKAHEAD: (u32, u32) = (1, 16);
const ARMOR: (u32, u32) = (0, 3);
const SIGHT: (Scalar, Scalar) = (1.0, 500.0);
const NERVE: (Scalar, Scalar) = (0.1, 10.0);
const COVER_SEARCH: (Scalar, Scalar) = (0.0, 30.0);
/// An emplaced gun's traverse, degrees (a whole turn at most).
const ARC: (Scalar, Scalar) = (1.0, 360.0);
/// The cover a gun's shield gives from the front: never all of it.
const SHIELD: (Scalar, Scalar) = (0.0, 0.9);
/// What a unit or a structure may cost.
const PRICE: (u32, u32) = (0, 100_000);
/// Seconds between two squads of a unit bought in the assault.
const RECRUIT_COOLDOWN: (Scalar, Scalar) = (0.0, 600.0);

/// One thing wrong with the content, and what it's about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentProblem {
    pub subject: ContentSubject,
    pub problem: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContentSubject {
    Content,
    Unit(String),
    Weapon(String),
    MovementClass(String),
    Steering,
    Combat,
    Behavior,
    Structure(String),
    Orders,
    Territory,
    /// By index in `doctrines.json`.
    Doctrine(usize),
    Ability(String),
    /// By index in `abilities.json` (an id that's missing or used twice).
    Abilities(usize),
    /// `air.json`'s rules.
    Air,
    Aircraft(String),
}

impl fmt::Display for ContentProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.subject {
            ContentSubject::Content => write!(f, "content: ")?,
            ContentSubject::Unit(id) => write!(f, "unit \"{id}\": ")?,
            ContentSubject::Weapon(id) => write!(f, "weapon \"{id}\": ")?,
            ContentSubject::MovementClass(id) => write!(f, "movement class \"{id}\": ")?,
            ContentSubject::Steering => write!(f, "steering: ")?,
            ContentSubject::Combat => write!(f, "combat: ")?,
            ContentSubject::Behavior => write!(f, "behavior: ")?,
            ContentSubject::Structure(id) => write!(f, "structure \"{id}\": ")?,
            ContentSubject::Orders => write!(f, "orders: ")?,
            ContentSubject::Territory => write!(f, "territory: ")?,
            ContentSubject::Doctrine(i) => write!(f, "doctrines[{i}]: ")?,
            ContentSubject::Ability(id) => write!(f, "ability \"{id}\": ")?,
            ContentSubject::Abilities(i) => write!(f, "abilities[{i}]: ")?,
            ContentSubject::Air => write!(f, "air: ")?,
            ContentSubject::Aircraft(id) => write!(f, "aircraft \"{id}\": ")?,
        }
        f.write_str(&self.problem)
    }
}

/// Collects problems about one subject.
struct Report<'a> {
    problems: &'a mut Vec<ContentProblem>,
    subject: ContentSubject,
}

impl Report<'_> {
    fn push(&mut self, problem: String) {
        self.problems.push(ContentProblem {
            subject: self.subject.clone(),
            problem,
        });
    }

    fn id(&mut self, id: &str, earlier: &[&str]) {
        if id.is_empty() {
            self.push("id is empty".into());
        } else if !is_snake_case(id) {
            self.push("id must be snake_case (a-z, 0-9 and _)".into());
        } else if earlier.contains(&id) {
            self.push("id is used twice".into());
        }
    }

    fn name(&mut self, name: &str) {
        if name.trim().is_empty() {
            self.push("name is empty".into());
        }
    }

    fn positive(&mut self, field: &str, v: Scalar) {
        if !(v.is_finite() && v > 0.0) {
            self.push(format!("{field} must be positive, got {v}"));
        }
    }

    fn non_negative(&mut self, field: &str, v: Scalar) {
        if !(v.is_finite() && v >= 0.0) {
            self.push(format!("{field} must be zero or more, got {v}"));
        }
    }

    fn between(&mut self, field: &str, v: Scalar, (lo, hi): (Scalar, Scalar)) {
        if !(v.is_finite() && (lo..=hi).contains(&v)) {
            self.push(format!("{field} must be between {lo} and {hi}, got {v}"));
        }
    }

    fn between_u32(&mut self, field: &str, v: u32, (lo, hi): (u32, u32)) {
        if !(lo..=hi).contains(&v) {
            self.push(format!("{field} must be between {lo} and {hi}, got {v}"));
        }
    }
}

pub(super) fn is_snake_case(id: &str) -> bool {
    id.starts_with(|c: char| c.is_ascii_lowercase())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

pub(super) fn load(def: &ContentDef) -> Result<Content, Vec<ContentProblem>> {
    let mut problems = Vec::new();
    let mut content = Report {
        problems: &mut problems,
        subject: ContentSubject::Content,
    };
    if def.units.is_empty() {
        content.push("no units".into());
    }
    if def.weapons.is_empty() {
        content.push("no weapons".into());
    }
    if def.movement.classes.is_empty() {
        content.push("no movement classes".into());
    }
    if def.units.len() > usize::from(u16::MAX) {
        content.push("too many units".into());
    }
    if def.weapons.len() > usize::from(u16::MAX) {
        content.push("too many weapons".into());
    }
    if def.movement.classes.len() > usize::from(u8::MAX) {
        content.push("too many movement classes".into());
    }

    let classes = classes(&def.movement.classes, &mut problems);
    steering(&def.movement.steering, &mut problems);
    let weapons = combat::weapons(&def.weapons, &mut problems);
    let (air, aircraft) = air::air(&def.air, &def.weapons, &mut problems);
    combat::combat(&def.combat, &mut problems);
    behavior::behavior(&def.behavior, &mut problems);
    let units = units(def, &mut problems);
    let structures = structures::structures(&def.structures, &def.movement.classes, &mut problems);
    structures::orders(def.orders, &mut problems);
    territory::territory(&def.territory, &mut problems);
    let abilities = abilities::abilities(
        &def.abilities,
        &abilities::Parts {
            units: &def.units,
            structures: &def.structures,
            air: &def.air,
        },
        &mut problems,
    );
    let doctrines = doctrines::doctrines(
        &def.doctrines,
        &def.abilities,
        def.orders.zone.max_side,
        &mut problems,
    );
    if def.structures.len() > usize::from(u16::MAX) {
        problems.push(ContentProblem {
            subject: ContentSubject::Content,
            problem: "too many structures".into(),
        });
    }

    if problems.is_empty() {
        Ok(Content {
            units,
            weapons,
            classes,
            steering: def.movement.steering,
            combat: CombatRules::new(&def.combat),
            behavior: BehaviorRules::new(&def.behavior),
            structures,
            orders: def.orders,
            territory: TerritoryRules::new(&def.territory),
            doctrines,
            abilities,
            air,
            aircraft,
        })
    } else {
        Err(problems)
    }
}

fn classes(defs: &[MovementClassDef], problems: &mut Vec<ContentProblem>) -> Vec<MovementClass> {
    let mut seen: Vec<&str> = Vec::new();
    for class in defs {
        let mut r = Report {
            problems: &mut *problems,
            subject: ContentSubject::MovementClass(class.id.clone()),
        };
        r.id(&class.id, &seen);
        r.name(&class.name);
        for kind in GroundKind::ALL {
            if let Cost::Factor(f) = class.cost.get(kind) {
                r.between(&format!("cost of {}", kind.name()), f, COST);
            }
        }
        r.positive("turnRate", class.turn_rate);
        r.non_negative("holdSpeed", class.hold_speed);
        if class.cost.open.factor().is_none() {
            r.push("open ground must be passable".into());
        }
        seen.push(&class.id);
    }
    defs.iter().map(MovementClass::new).collect()
}

fn steering(s: &SteeringDef, problems: &mut Vec<ContentProblem>) {
    let mut r = Report {
        problems,
        subject: ContentSubject::Steering,
    };
    r.non_negative("separationGap", s.separation_gap);
    r.non_negative("separationStrength", s.separation_strength);
    r.positive("spacing", s.spacing);
    r.between_u32("lookahead", s.lookahead, LOOKAHEAD);
    r.positive("wadeSpeed", s.wade_speed);
}

fn units(def: &ContentDef, problems: &mut Vec<ContentProblem>) -> Vec<Unit> {
    let mut seen: Vec<&str> = Vec::new();
    let mut units = Vec::with_capacity(def.units.len());
    for unit in &def.units {
        let mut r = Report {
            problems: &mut *problems,
            subject: ContentSubject::Unit(unit.id.clone()),
        };
        r.id(&unit.id, &seen);
        r.name(&unit.name);
        r.between_u32("squadSize", unit.squad_size, SQUAD_SIZE);
        r.positive("speed", unit.speed);
        r.between("radius", unit.radius, RADIUS);
        r.positive("health", unit.health);
        r.between_u32("armor", u32::from(unit.armor), ARMOR);
        r.between("sight", unit.sight, SIGHT);
        r.between("nerve", unit.nerve, NERVE);
        r.between("cover", unit.cover, COVER_SEARCH);
        r.between_u32("cost", unit.cost, PRICE);
        r.between("recruit cooldown", unit.recruit.cooldown, RECRUIT_COOLDOWN);
        let movement = def
            .movement
            .classes
            .iter()
            .position(|c| c.id == unit.movement);
        if movement.is_none() {
            r.push(format!("unknown movement class \"{}\"", unit.movement));
        }
        let weapon = def.weapons.iter().position(|w| w.id == unit.weapon);
        // A weapon may reach past the unit's own sight (a sniper): it fires at what its
        // side sees.
        if weapon.is_none() {
            r.push(format!("unknown weapon \"{}\"", unit.weapon));
        }
        if let MobilityDef::Emplaced { arc, shield } = unit.mobility {
            r.between("mobility arc", arc, ARC);
            r.between("mobility shield", shield, SHIELD);
            if unit.garrison || unit.wires || unit.builds {
                r.push("an emplaced unit can't garrison, wire or build: it never moves".into());
            }
        }
        if let CrewDef::Served { guns } = unit.crew {
            r.between_u32("crew guns", guns, (1, unit.squad_size.max(1)));
        }
        seen.push(&unit.id);
        units.push(Unit {
            id: unit.id.clone(),
            name: unit.name.clone(),
            squad_size: unit.squad_size,
            speed: unit.speed,
            movement: MovementClassId(movement.and_then(|i| u8::try_from(i).ok()).unwrap_or(0)),
            radius: unit.radius,
            health: unit.health,
            armor: unit.armor,
            sight: unit.sight,
            weapon: WeaponDefId(weapon.and_then(|i| u16::try_from(i).ok()).unwrap_or(0)),
            nerve: unit.nerve,
            cover_search: unit.cover,
            garrison: unit.garrison,
            wires: unit.wires,
            builds: unit.builds,
            mobility: Mobility::new(unit.mobility),
            crew: Crew::new(unit.crew),
            cost: unit.cost,
            recruit_cooldown: Duration::from_seconds(unit.recruit.cooldown),
            role: unit.role.clone(),
            strong: unit.strong.clone(),
            weak: unit.weak.clone(),
        });
    }
    units
}
