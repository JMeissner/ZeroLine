//! Typed IDs.
//!
//! Stores whose entries come and go (agents, squads, later structures) use generational
//! slotmap keys, so a dead agent's ID never points at a new agent. Stores that are filled
//! at load and never shrink (sectors, destructibles, content definitions) use plain index
//! newtypes.

use serde::{Deserialize, Serialize};

slotmap::new_key_type! {
    pub struct AgentId;
    pub struct SquadId;
}

/// A sector of the map: an index into `Sectors`, in the order the map file lists them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SectorId(pub u16);

/// A bridge or building: an index into the map's destructibles, in file order. Commands
/// name destructibles by it, so it crosses to the client as a plain number.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct DestructibleId(pub u16);

/// A unit definition: an index into `Content`'s units, in `units.json` order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UnitDefId(pub u16);

/// A weapon: an index into `Content`'s weapons, in `weapons.json` order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WeaponDefId(pub u16);

/// A movement class: an index into `Content`'s classes, in `movement.json` order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MovementClassId(pub u8);

impl SectorId {
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

impl DestructibleId {
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

impl UnitDefId {
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

impl WeaponDefId {
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

impl MovementClassId {
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}
