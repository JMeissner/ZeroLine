//! The agent store: every dot on the battlefield.
//!
//! Field owners (one writer per piece of state):
//! - `behavior` writes `heading` and `desired`.
//! - `movement` writes `prev_pos` and `pos`.
//! - `forces` spawns and removes agents.

use serde::Deserialize;
use slotmap::SlotMap;

use crate::core::ids::AgentId;
use crate::core::math::{Bounds, Scalar, Vec2, vec2};
use crate::core::rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Side {
    Defender = 0,
    Attacker = 1,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Agent {
    pub side: Side,
    /// Position at the start of the last tick. Sent in snapshots so the client can interpolate.
    pub prev_pos: Vec2,
    pub pos: Vec2,
    /// Direction the agent is facing, in radians, in `[0, τ)`.
    pub heading: Scalar,
    /// The velocity behavior asks for (m/s). Movement adds separation and moves the agent.
    pub desired: Vec2,
}

impl Agent {
    pub fn new(side: Side, pos: Vec2, heading: Scalar) -> Agent {
        Agent {
            side,
            prev_pos: pos,
            pos,
            heading,
            desired: Vec2::ZERO,
        }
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

    /// `(id, position)` of every agent, for rebuilding the spatial hash.
    pub fn positions(&self) -> impl Iterator<Item = (AgentId, Vec2)> {
        self.store.iter().map(|(id, a)| (id, a.pos))
    }
}

/// How many agents a setup spawns.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Population {
    pub count: u32,
}

/// Spawns `population` at uniform random positions with random headings,
/// alternating between the two sides.
pub fn spawn_population(
    agents: &mut Agents,
    bounds: Bounds,
    population: Population,
    rng: &mut Rng,
) {
    for i in 0..population.count {
        let side = if i % 2 == 0 {
            Side::Defender
        } else {
            Side::Attacker
        };
        let pos = vec2(
            rng.range_f32(0.0, bounds.width),
            rng.range_f32(0.0, bounds.height),
        );
        let heading = rng.angle();
        agents.spawn(Agent::new(side, pos, heading));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOUNDS: Bounds = Bounds {
        width: 100.0,
        height: 50.0,
    };

    #[test]
    fn spawn_population_fills_the_bounds_with_both_sides() {
        let mut agents = Agents::default();
        let mut rng = Rng::new(1, 1);
        spawn_population(&mut agents, BOUNDS, Population { count: 101 }, &mut rng);

        assert_eq!(agents.len(), 101);
        assert!(agents.iter().all(|(_, a)| BOUNDS.contains(a.pos)));
        assert!(agents.iter().all(|(_, a)| a.prev_pos == a.pos));
        let defenders = agents
            .iter()
            .filter(|(_, a)| a.side == Side::Defender)
            .count();
        assert_eq!(defenders, 51);
    }

    #[test]
    fn removed_ids_stay_dead() {
        let mut agents = Agents::default();
        let a = agents.spawn(Agent::new(Side::Defender, Vec2::ZERO, 0.0));
        agents.remove(a);
        let b = agents.spawn(Agent::new(Side::Attacker, Vec2::ZERO, 0.0));
        assert!(agents.get(a).is_none());
        assert_eq!(agents.get(b).map(|x| x.side), Some(Side::Attacker));
    }
}
