//! Moves agents. The only writer of agent positions.
//!
//! M1: integrate the desired velocity, push apart from close neighbors, stay in bounds.
//! Flow fields and steering arrive in M3.

use serde::Deserialize;

use crate::core::clock::TICK_SECONDS;
use crate::core::ids::AgentId;
use crate::core::math::{Bounds, Scalar, Vec2, vec2};
use crate::core::spatial::SpatialHash;
use crate::forces::Agents;

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct SeparationTuning {
    /// Agents closer than this (m) push each other apart.
    pub radius: Scalar,
    /// Push speed (m/s) between two agents at the same spot; falls off linearly to 0 at `radius`.
    pub strength: Scalar,
}

/// Moves every agent by one tick. Neighbors come from `spatial`, which still holds the
/// positions from the start of the tick, so the result doesn't depend on visit order.
pub fn move_agents(
    agents: &mut Agents,
    spatial: &SpatialHash,
    bounds: &Bounds,
    tuning: &SeparationTuning,
) {
    for (id, agent) in agents.iter_mut() {
        let push = separation(id, agent.pos, spatial, *tuning);
        agent.prev_pos = agent.pos;
        agent.pos = bounds.clamp(agent.pos + (agent.desired + push) * TICK_SECONDS);
        debug_assert!(
            agent.pos.is_finite(),
            "agent {id:?} has a non-finite position"
        );
    }
}

fn separation(id: AgentId, pos: Vec2, spatial: &SpatialHash, tuning: SeparationTuning) -> Vec2 {
    let mut push = Vec2::ZERO;
    if tuning.radius <= 0.0 {
        return push;
    }
    spatial.for_each_within(pos, tuning.radius, |other| {
        if other.id == id {
            return;
        }
        let away = pos - other.pos;
        let distance = away.length();
        let direction = if distance > 1e-4 {
            away / distance
        } else {
            // Two agents on the same spot: split them along x, by ID, so it's deterministic.
            if id < other.id {
                vec2(-1.0, 0.0)
            } else {
                vec2(1.0, 0.0)
            }
        };
        push += direction * (tuning.strength * (1.0 - distance / tuning.radius));
    });
    push
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::math::vec2;
    use crate::forces::{Agent, Side};
    use crate::testing::{TestMap, TestWorld, at};
    use proptest::prelude::*;

    const NO_SEPARATION: SeparationTuning = SeparationTuning {
        radius: 0.0,
        strength: 0.0,
    };

    #[test]
    fn integrates_the_desired_velocity() {
        let mut w = TestWorld::new()
            .agent(Side::Defender, at(10.0, 10.0))
            .build();
        for (_, a) in w.agents.iter_mut() {
            a.desired = vec2(2.0, -1.0);
        }
        move_agents(&mut w.agents, &w.spatial, &w.map.bounds(), &NO_SEPARATION);
        let a = w.agents.iter().next().unwrap().1;
        assert_eq!(a.prev_pos, at(10.0, 10.0));
        assert!((a.pos - at(10.1, 9.95)).length() < 1e-5);
    }

    #[test]
    fn overlapping_agents_move_apart() {
        let tuning = SeparationTuning {
            radius: 2.0,
            strength: 4.0,
        };
        let mut w = TestWorld::new()
            .agent(Side::Defender, at(10.0, 10.0))
            .agent(Side::Attacker, at(10.5, 10.0))
            .agent(Side::Attacker, at(30.0, 30.0))
            .agent(Side::Attacker, at(30.0, 30.0))
            .build();
        move_agents(&mut w.agents, &w.spatial, &w.map.bounds(), &tuning);

        let pos: Vec<Vec2> = w.agents.iter().map(|(_, a)| a.pos).collect();
        assert!(pos[1].x - pos[0].x > 0.5, "{pos:?}");
        assert!(
            (pos[3] - pos[2]).length() > 0.0,
            "same-spot agents must split"
        );
    }

    #[test]
    fn prev_pos_is_the_position_before_the_move() {
        let mut w = TestWorld::new().agent(Side::Defender, at(5.0, 5.0)).build();
        for (_, a) in w.agents.iter_mut() {
            a.desired = vec2(1.0, 0.0);
        }
        for _ in 0..3 {
            let before: Vec<Vec2> = w.agents.iter().map(|(_, a)| a.pos).collect();
            move_agents(&mut w.agents, &w.spatial, &w.map.bounds(), &NO_SEPARATION);
            let prev: Vec<Vec2> = w.agents.iter().map(|(_, a)| a.prev_pos).collect();
            assert_eq!(before, prev);
        }
    }

    proptest! {
        #[test]
        fn agents_never_leave_the_bounds(
            starts in prop::collection::vec((0.0f32..20.0, 0.0f32..20.0, -20.0f32..20.0, -20.0f32..20.0), 1..40),
        ) {
            let tuning = SeparationTuning { radius: 1.5, strength: 3.0 };
            let mut w = TestWorld::new().map(TestMap::open(10, 10)).build();
            for &(x, y, vx, vy) in &starts {
                let mut agent = Agent::new(Side::Defender, at(x, y), 0.0);
                agent.desired = vec2(vx, vy);
                w.agents.spawn(agent);
            }
            for _ in 0..200 {
                w.spatial.rebuild(w.agents.positions());
                move_agents(&mut w.agents, &w.spatial, &w.map.bounds(), &tuning);
                prop_assert!(w.agents.iter().all(|(_, a)| w.map.bounds().contains(a.pos)));
            }
        }
    }
}
