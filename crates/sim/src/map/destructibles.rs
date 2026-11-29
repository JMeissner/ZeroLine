//! Bridges and buildings: things on the map that can be destroyed.
//!
//! Created at load, never removed. Their only writer will be `map::demolish` (M3, with
//! its first caller, the debug "blow bridge" command).

use crate::core::grid::{Cell, CellRect};
use crate::core::math::Scalar;
use crate::map::def::{CellArea, DestructibleDef};

#[derive(Clone, Debug, PartialEq)]
pub struct Destructible {
    pub kind: DestructibleKind,
    pub name: String,
    pub area: CellRect,
    pub state: DestructibleState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DestructibleKind {
    Bridge,
    Building { capacity: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DestructibleState {
    Intact { hp: Scalar },
    Destroyed,
}

impl Destructible {
    /// An intact destructible from its (already validated) definition.
    pub fn from_def(def: &DestructibleDef) -> Destructible {
        let kind = match *def {
            DestructibleDef::Bridge { .. } => DestructibleKind::Bridge,
            DestructibleDef::Building { capacity, .. } => DestructibleKind::Building { capacity },
        };
        Destructible {
            kind,
            name: def.name().to_owned(),
            area: cell_rect(def.area()),
            state: DestructibleState::Intact { hp: def.hp() },
        }
    }
}

/// The inclusive cell rectangle of a non-empty area.
pub fn cell_rect(area: CellArea) -> CellRect {
    CellRect {
        min: Cell {
            x: area.x,
            y: area.y,
        },
        max: Cell {
            x: area.x + area.width - 1,
            y: area.y + area.height - 1,
        },
    }
}
