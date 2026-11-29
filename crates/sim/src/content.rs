//! Content: unit and movement definitions, validated once at load, read-only afterwards.
//!
//! `ContentDef` is the raw JSON. `Content::load` checks all of it (collecting every
//! problem) and turns string ids into index newtypes assigned in file order.

mod catalog;
pub mod defs;
mod load;

pub use catalog::{Catalog, CatalogClass, CatalogUnit};
pub use defs::{
    ContentDef, Cost, GroundCosts, Impassable, MovementClassDef, MovementDef, SteeringDef, UnitDef,
};
pub use load::{ContentProblem, ContentSubject};

use crate::core::ids::{MovementClassId, UnitDefId};
use crate::core::math::Scalar;
use crate::map::GroundKind;

#[derive(Clone, Debug, PartialEq)]
pub struct Content {
    units: Vec<Unit>,
    classes: Vec<MovementClass>,
    steering: SteeringDef,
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
}

/// A validated movement class: a cost factor per kind of ground, `None` where impassable.
#[derive(Clone, Debug, PartialEq)]
pub struct MovementClass {
    pub id: String,
    pub name: String,
    costs: [Option<Scalar>; GroundKind::COUNT],
}

impl MovementClass {
    pub fn new(id: String, name: String, costs: &GroundCosts) -> MovementClass {
        MovementClass {
            id,
            name,
            costs: GroundKind::ALL.map(|kind| costs.get(kind).factor()),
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
