//! The squad store. A squad holds only facts (its unit, side and order); its members are
//! the agents whose `squad` names it, and its status is derived (`behavior::status`).

use serde::{Deserialize, Serialize};
use slotmap::{Key, KeyData, SlotMap};

use crate::core::ids::{SquadId, UnitDefId};
use crate::core::math::Vec2;
use crate::forces::Side;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Squad {
    pub unit: UnitDefId,
    pub side: Side,
    /// Written only by `orders::apply`. A squad keeps its order after arriving.
    pub order: SquadOrder,
}

/// What a squad was told to do. The state machine (advancing, in contact, …) is M5.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum SquadOrder {
    #[default]
    Hold,
    /// Go to `to` (m) and stay there.
    MoveTo { to: Vec2 },
}

/// How the client names a squad: its slotmap key split into two `u32`s, so it crosses to
/// JS without a `bigint`. Squads spawned by the setup get refs in setup order, starting at
/// `{ index: 1, version: 1 }`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct SquadRef {
    pub index: u32,
    pub version: u32,
}

impl SquadRef {
    #[allow(clippy::cast_possible_truncation)] // splitting the u64 is the point
    pub fn of(id: SquadId) -> SquadRef {
        let ffi = id.data().as_ffi();
        SquadRef {
            index: ffi as u32,
            version: (ffi >> 32) as u32,
        }
    }

    /// The squad ID this ref names, if it's one a squad could have had. Whether that squad
    /// is alive is up to the store.
    fn id(self) -> Option<SquadId> {
        let id = SquadId::from(KeyData::from_ffi(
            (u64::from(self.version) << 32) | u64::from(self.index),
        ));
        // `from_ffi` forces the version odd; an even one was invented.
        (SquadRef::of(id) == self).then_some(id)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Squads {
    store: SlotMap<SquadId, Squad>,
}

impl Squads {
    pub fn spawn(&mut self, squad: Squad) -> SquadId {
        self.store.insert(squad)
    }

    pub fn remove(&mut self, id: SquadId) -> Option<Squad> {
        self.store.remove(id)
    }

    pub fn get(&self, id: SquadId) -> Option<&Squad> {
        self.store.get(id)
    }

    pub fn get_mut(&mut self, id: SquadId) -> Option<&mut Squad> {
        self.store.get_mut(id)
    }

    /// The live squad a ref names. A stale or invented ref finds nothing.
    pub fn find(&self, r: SquadRef) -> Option<SquadId> {
        r.id().filter(|&id| self.store.contains_key(id))
    }

    pub fn len(&self) -> usize {
        self.store.len()
    }

    pub fn is_empty(&self) -> bool {
        self.store.is_empty()
    }

    /// All squads in store order (deterministic).
    pub fn iter(&self) -> impl Iterator<Item = (SquadId, &Squad)> {
        self.store.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn squad() -> Squad {
        Squad {
            unit: UnitDefId(0),
            side: Side::Attacker,
            order: SquadOrder::Hold,
        }
    }

    #[test]
    fn the_first_squad_is_index_1_version_1() {
        let mut squads = Squads::default();
        let first = squads.spawn(squad());
        let second = squads.spawn(squad());
        assert_eq!(
            SquadRef::of(first),
            SquadRef {
                index: 1,
                version: 1
            }
        );
        assert_eq!(SquadRef::of(second).index, 2);
        assert_eq!(squads.find(SquadRef::of(second)), Some(second));
    }

    #[test]
    fn stale_and_invented_refs_find_nothing() {
        let mut squads = Squads::default();
        let id = squads.spawn(squad());
        let r = SquadRef::of(id);
        assert_eq!(squads.find(SquadRef { version: 0, ..r }), None);
        assert_eq!(squads.find(SquadRef { version: 3, ..r }), None);
        assert_eq!(squads.find(SquadRef { index: 9, ..r }), None);
        assert_eq!(squads.find(SquadRef { index: 0, ..r }), None);
    }

    #[test]
    fn orders_are_tagged_by_kind() {
        let order: SquadOrder =
            serde_json::from_str(r#"{ "kind": "moveTo", "to": { "x": 1, "y": 2 } }"#).unwrap();
        assert_eq!(
            order,
            SquadOrder::MoveTo {
                to: crate::core::math::vec2(1.0, 2.0)
            }
        );
        let hold: SquadOrder = serde_json::from_str(r#"{ "kind": "hold" }"#).unwrap();
        assert_eq!(hold, SquadOrder::Hold);
    }
}
