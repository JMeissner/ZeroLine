//! The squad store. A squad holds only facts (its unit, side, order, state and morale);
//! its members are the agents whose `squad` names it, and its status is derived
//! (`behavior::status`).

use serde::{Deserialize, Serialize};
use slotmap::SlotMap;

use crate::behavior::SquadState;
use crate::content::Unit;
use crate::core::grid::Cell;
use crate::core::ids::{DestructibleId, FrontId, SquadId, UnitDefId, key_from_parts, key_parts};
use crate::core::math::{Scalar, Vec2};
use crate::forces::{PerSide, Side};
use crate::map::Map;
use crate::zones::ZoneRef;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Squad {
    pub unit: UnitDefId,
    pub side: Side,
    /// The intention. Written only by `orders::apply`. A squad keeps its order after
    /// arriving, and goes back to it after it rallies.
    pub order: SquadOrder,
    /// How it carries the order out right now. Written only by `behavior::update_squads`.
    pub state: SquadState,
    /// 0–1, starting at 1. Written only by `morale::update`.
    pub morale: Scalar,
    /// The attack's front it came in on (a wave's squads); the main front for everyone
    /// else. Fixed at spawn.
    pub front: FrontId,
}

impl Squad {
    /// A fresh squad: full morale, in the state its order starts in.
    pub fn new(unit: UnitDefId, side: Side, order: SquadOrder) -> Squad {
        Squad {
            unit,
            side,
            order,
            state: SquadState::starting(order),
            morale: 1.0,
            front: FrontId::MAIN,
        }
    }

    /// Whether it's a gun that stands on its point for good. One bought during the assault is
    /// towed there first (plan M24): then it's `Advancing`.
    pub fn planted(&self, unit: &Unit) -> bool {
        unit.mobility.emplaced() && self.state != SquadState::Advancing
    }

    /// Whether it's a gun on its way to its point: it can't fire.
    pub fn towed(&self, unit: &Unit) -> bool {
        unit.mobility.emplaced() && self.state == SquadState::Advancing
    }
}

/// What a squad was told to do. How it does it is its `SquadState`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum SquadOrder {
    #[default]
    Hold,
    /// Advance to `to` (m): stop and fight on contact, then go on. Stay there.
    MoveTo { to: Vec2 },
    /// Go to `to` (m) through fire, firing on the move, without stopping for contact.
    Assault { to: Vec2 },
    /// Walk to the building and take seats inside.
    Garrison { building: DestructibleId },
    /// Hold a share of a zone: go to it the `approach` way (an advance stops to fight on
    /// contact), spread over it, and go back to it after a fall back.
    HoldZone {
        zone: ZoneRef,
        #[serde(default)]
        approach: ZoneApproach,
    },
    /// Advance to the bridge's end nearer the side's home and wire it for demolition
    /// (engineers; `demolition::wire` counts the work).
    Wire { bridge: DestructibleId },
    /// Build the line laid out from the cell `from` to the cell `to` during the assault, piece
    /// by piece, each cell in order (engineers; `construction::work` counts the work). Done,
    /// hold where it stands.
    Construct { from: Cell, to: Cell },
    /// Stand at `at` (m) facing `toward`, for good: an emplaced gun, placed in prep, or bought
    /// in the assault and towed there.
    Emplaced { at: Vec2, toward: Vec2 },
}

/// How a squad goes to the zone it's ordered to hold.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum ZoneApproach {
    /// Stopping to fight on contact.
    #[default]
    Advance,
    /// Through fire, firing on the move, without stopping.
    Assault,
}

impl SquadOrder {
    /// Hold `zone`, advancing to it.
    pub fn hold_zone(zone: ZoneRef) -> SquadOrder {
        SquadOrder::HoldZone {
            zone,
            approach: ZoneApproach::Advance,
        }
    }

    /// The zone it holds, for `HoldZone`.
    pub fn zone(self) -> Option<ZoneRef> {
        match self {
            SquadOrder::HoldZone { zone, .. } => Some(zone),
            _ => None,
        }
    }

    /// The point it sends the squad to, for orders that name one.
    pub fn to(self) -> Option<Vec2> {
        match self {
            SquadOrder::MoveTo { to } | SquadOrder::Assault { to } => Some(to),
            SquadOrder::Hold
            | SquadOrder::Garrison { .. }
            | SquadOrder::HoldZone { .. }
            | SquadOrder::Wire { .. }
            | SquadOrder::Construct { .. }
            | SquadOrder::Emplaced { .. } => None,
        }
    }

    /// The point it sends a squad of `side` to: its target, or the bridge's nearer end.
    pub fn point(self, side: Side, home: &PerSide<Vec2>, map: &Map) -> Option<Vec2> {
        match self {
            SquadOrder::Wire { bridge } => Some(map.bridge_end(bridge, home.get(side))),
            _ => self.to(),
        }
    }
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
    pub fn of(id: SquadId) -> SquadRef {
        let (index, version) = key_parts(id);
        SquadRef { index, version }
    }

    /// The squad ID this ref names, if it's one a squad could have had. Whether that squad
    /// is alive is up to the store.
    fn id(self) -> Option<SquadId> {
        key_from_parts(self.index, self.version)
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
        Squad::new(UnitDefId(0), Side::Attacker, SquadOrder::Hold)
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
        let garrison: SquadOrder =
            serde_json::from_str(r#"{ "kind": "garrison", "building": 6 }"#).unwrap();
        assert_eq!(
            garrison,
            SquadOrder::Garrison {
                building: DestructibleId(6)
            }
        );
        let assault: SquadOrder =
            serde_json::from_str(r#"{ "kind": "assault", "to": { "x": 1, "y": 2 } }"#).unwrap();
        assert_eq!(assault.to(), Some(crate::core::math::vec2(1.0, 2.0)));
    }
}
