//! Typed IDs.
//!
//! Stores whose entries come and go (agents, later squads and structures) use generational
//! slotmap keys, so a dead agent's ID never points at a new agent. Stores that are filled
//! at load and never shrink (sectors, destructibles) use plain index newtypes.

slotmap::new_key_type! {
    pub struct AgentId;
}

/// A sector of the map: an index into `Sectors`, in the order the map file lists them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SectorId(pub u16);

/// A bridge or building: an index into the map's destructibles, in file order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DestructibleId(pub u16);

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
