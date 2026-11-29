//! Typed, generational IDs. A dead agent's ID never points at a new agent.
//! More IDs (`SquadId`, `SectorId`, …) join here as their stores appear.

slotmap::new_key_type! {
    pub struct AgentId;
}
