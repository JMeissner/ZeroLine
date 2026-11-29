//! M1 stand-in behavior: agents drift around at random and turn back from the edges.
//! It gives the core a realistic load (rng, trig, neighbor queries) until M3 replaces
//! it with squads and flow fields.

use serde::Deserialize;

use crate::core::clock::TICK_SECONDS;
use crate::core::math::{Bounds, Scalar, Vec2, angle_diff, wrap_angle};
use crate::core::rng::Rng;
use crate::forces::Agents;

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct WanderTuning {
    /// Walking speed, m/s.
    pub speed: Scalar,
    /// Largest random turn, radians per second.
    pub turn_rate: Scalar,
    /// Within this distance of an edge (m), agents also turn toward the center.
    pub edge_margin: Scalar,
}

/// Sets each agent's `heading` and `desired` velocity. Agents are visited in store
/// order, and every agent draws exactly one random number, so the rng sequence is fixed.
pub fn wander(agents: &mut Agents, bounds: &Bounds, tuning: &WanderTuning, rng: &mut Rng) {
    let max_turn = tuning.turn_rate * TICK_SECONDS;
    let center = bounds.center();

    for (_, agent) in agents.iter_mut() {
        let mut heading = agent.heading + rng.range_f32(-max_turn, max_turn);
        if bounds.distance_to_edge(agent.pos) < tuning.edge_margin {
            let inward = (center - agent.pos).angle();
            heading += angle_diff(heading, inward).clamp(-max_turn, max_turn);
        }
        agent.heading = wrap_angle(heading);
        agent.desired = Vec2::from_angle(agent.heading) * tuning.speed;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::math::{PI, vec2};
    use crate::forces::{Agent, Side};

    const BOUNDS: Bounds = Bounds {
        width: 100.0,
        height: 100.0,
    };

    fn one_agent(pos: Vec2, heading: Scalar) -> Agents {
        let mut agents = Agents::default();
        agents.spawn(Agent::new(Side::Defender, pos, heading));
        agents
    }

    fn heading_of(agents: &Agents) -> Scalar {
        agents.iter().next().unwrap().1.heading
    }

    #[test]
    fn without_turning_an_agent_keeps_its_heading_and_speed() {
        let tuning = WanderTuning {
            speed: 2.0,
            turn_rate: 0.0,
            edge_margin: 5.0,
        };
        let mut agents = one_agent(vec2(50.0, 50.0), 1.0);
        let mut rng = Rng::new(1, 1);
        for _ in 0..50 {
            wander(&mut agents, &BOUNDS, &tuning, &mut rng);
        }
        let agent = agents.iter().next().unwrap().1;
        assert!((agent.heading - 1.0).abs() < 1e-6);
        assert!((agent.desired.length() - 2.0).abs() < 1e-5);
    }

    #[test]
    fn near_an_edge_an_agent_turns_inward() {
        let tuning = WanderTuning {
            speed: 1.0,
            turn_rate: 1.0,
            edge_margin: 10.0,
        };
        // At the left edge, facing left (away from the center).
        let mut agents = one_agent(vec2(2.0, 50.0), PI);
        let mut rng = Rng::new(3, 3);
        for _ in 0..20 {
            wander(&mut agents, &BOUNDS, &tuning, &mut rng);
        }
        // Random turns alone cancel out; the inward pull adds one full turn step per tick,
        // so after 20 ticks (1 s) the agent has turned at least partly toward +x.
        let away_from_center = angle_diff(heading_of(&agents), PI).abs();
        assert!(away_from_center > 0.3, "turned only {away_from_center} rad");
    }

    #[test]
    fn headings_stay_wrapped() {
        let tuning = WanderTuning {
            speed: 1.0,
            turn_rate: 50.0,
            edge_margin: 0.0,
        };
        let mut agents = one_agent(vec2(50.0, 50.0), 0.0);
        let mut rng = Rng::new(5, 5);
        for _ in 0..500 {
            wander(&mut agents, &BOUNDS, &tuning, &mut rng);
            let h = heading_of(&agents);
            assert!((0.0..crate::core::math::TAU).contains(&h), "{h}");
        }
    }
}
