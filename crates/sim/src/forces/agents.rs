//! The agent store: every dot on the battlefield.

use slotmap::SlotMap;

use crate::core::ids::{AgentId, SquadId};
use crate::core::math::{Scalar, Vec2};

/// One soldier (or vehicle). Its side, unit and order come from its squad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Agent {
    pub squad: SquadId,
    /// Position at the start of the last tick. Sent in snapshots so the client can interpolate.
    pub prev_pos: Vec2,
    pub pos: Vec2,
    /// Direction the agent is facing, in radians, in `[0, τ)`.
    pub heading: Scalar,
    /// The velocity behavior asks for (m/s). Movement adds separation and moves the agent.
    pub desired: Vec2,
    /// Hit points left. Written only by `forces::apply_hits`; at zero the agent is removed.
    pub health: Scalar,
    /// 0–1: how much incoming fire has rattled it. Written only by `forces::apply_hits`.
    /// Statuses like "pinned" are derived from it, never stored.
    pub suppression: Scalar,
}

impl Agent {
    pub fn new(squad: SquadId, pos: Vec2, heading: Scalar, health: Scalar) -> Agent {
        Agent {
            squad,
            prev_pos: pos,
            pos,
            heading,
            desired: Vec2::ZERO,
            health,
            suppression: 0.0,
        }
    }

    /// Whether it's moving under its own power (behavior wants a velocity).
    pub fn moving(&self) -> bool {
        self.desired.length_squared() > 0.01
    }
}

#[derive(Clone, Debug, Default)]
pub struct Agents {
    store: SlotMap<AgentId, Agent>,
}

impl Agents {
    pub fn spawn(&mut self, agent: Agent) -> AgentId {
        self.store.insert(agent)
    }

    pub fn remove(&mut self, id: AgentId) -> Option<Agent> {
        self.store.remove(id)
    }

    pub fn get(&self, id: AgentId) -> Option<&Agent> {
        self.store.get(id)
    }

    pub fn get_mut(&mut self, id: AgentId) -> Option<&mut Agent> {
        self.store.get_mut(id)
    }

    pub fn len(&self) -> usize {
        self.store.len()
    }

    pub fn is_empty(&self) -> bool {
        self.store.is_empty()
    }

    /// All agents in store order (deterministic).
    pub fn iter(&self) -> impl Iterator<Item = (AgentId, &Agent)> {
        self.store.iter()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (AgentId, &mut Agent)> {
        self.store.iter_mut()
    }

    /// The agents of one squad, in store order.
    pub fn of_squad(&self, squad: SquadId) -> impl Iterator<Item = (AgentId, &Agent)> {
        self.store.iter().filter(move |(_, a)| a.squad == squad)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::math::Vec2;
    use slotmap::Key;

    #[test]
    fn removed_ids_stay_dead() {
        let squad = SquadId::null();
        let mut agents = Agents::default();
        let a = agents.spawn(Agent::new(squad, Vec2::ZERO, 0.0, 100.0));
        agents.remove(a);
        let b = agents.spawn(Agent::new(squad, Vec2::ZERO, 1.0, 100.0));
        assert!(agents.get(a).is_none());
        assert_eq!(agents.get(b).map(|x| x.heading), Some(1.0));
    }
}
