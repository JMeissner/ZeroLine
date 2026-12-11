//! Typed IDs.
//!
//! Stores whose entries come and go (agents, squads, later structures) use generational
//! slotmap keys, so a dead agent's ID never points at a new agent. Stores that are filled
//! at load and never shrink (sectors, destructibles, content definitions) use plain index
//! newtypes.

use serde::{Deserialize, Serialize};
use slotmap::{Key, KeyData};

slotmap::new_key_type! {
    pub struct AgentId;
    pub struct SquadId;
    /// A zone the player drew (`zones`).
    pub struct ZoneId;
    /// A placed structure (`map::Structures`).
    pub struct StructureId;
    /// An ability in flight (`abilities::Abilities`).
    pub struct StrikeId;
    /// A temporary condition on the battlefield (`abilities::Effects`).
    pub struct EffectId;
    /// Something flying (`air::Air`).
    pub struct AircraftId;
}

/// A slotmap key split into two `u32`s (index, version), so it crosses to JS without a
/// `bigint`. The first key of a store is `(1, 1)`.
#[allow(clippy::cast_possible_truncation)] // splitting the u64 is the point
pub fn key_parts<K: Key>(key: K) -> (u32, u32) {
    let ffi = key.data().as_ffi();
    (ffi as u32, (ffi >> 32) as u32)
}

/// The key `(index, version)` names, if it's one a store could have handed out. Whether it
/// is still alive is up to the store.
pub fn key_from_parts<K: Key>(index: u32, version: u32) -> Option<K> {
    let key = K::from(KeyData::from_ffi(
        (u64::from(version) << 32) | u64::from(index),
    ));
    // `from_ffi` forces the version odd; an even one was invented.
    (key_parts(key) == (index, version)).then_some(key)
}

/// A sector of the map: an index into `Sectors`, in the order the map file lists them.
/// Reports name sectors by it, so it crosses to the client as a plain number.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct SectorId(pub u16);

/// A bridge or building: an index into the map's destructibles, in file order. Commands
/// name destructibles by it, so it crosses to the client as a plain number.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct DestructibleId(pub u16);

/// A unit definition: an index into `Content`'s units, in `units.json` order. Commands
/// name units by it, as the catalog lists them.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct UnitDefId(pub u16);

/// A structure definition: an index into `Content`'s structures, in `structures.json` order.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct StructureDefId(pub u16);

/// An ability: an index into `Content`'s abilities, in `abilities.json` order. Commands
/// name abilities by it, as the catalog lists them.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AbilityDefId(pub u16);

impl AbilityDefId {
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// A weapon: an index into `Content`'s weapons, in `weapons.json` order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WeaponDefId(pub u16);

/// An aircraft kind: an index into `Content`'s aircraft, in `air.json` order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AircraftDefId(pub u16);

impl AircraftDefId {
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// A doctrine: an index into `Content`'s doctrines, in `doctrines.json` order.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct DoctrineId(pub u8);

impl DoctrineId {
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// A front of the attack: 0 the main one, `i + 1` the mission's `attack.fronts[i]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FrontId(pub u8);

impl FrontId {
    /// The attack's main front: every entry no listed front names.
    pub const MAIN: FrontId = FrontId(0);

    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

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

impl StructureDefId {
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
