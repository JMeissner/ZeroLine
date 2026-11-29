//! Test helpers: a small `TestWorld` builder, grown by each milestone.

use crate::behavior::WanderTuning;
use crate::core::math::{Bounds, Scalar, Vec2, vec2};
use crate::forces::{Agent, Population, Side};
use crate::movement::SeparationTuning;
use crate::setup::Setup;
use crate::world::World;

pub fn at(x: Scalar, y: Scalar) -> Vec2 {
    vec2(x, y)
}

/// The shipped debug setup (`content/debug/wander.json`).
pub fn wander_setup() -> Setup {
    serde_json::from_str(include_str!("../../../content/debug/wander.json"))
        .expect("wander.json parses")
}

/// Builds a `World` by hand: `TestWorld::new().bounds(50.0, 50.0).agent(Side::Defender, at(10.0, 10.0)).build()`.
pub struct TestWorld {
    setup: Setup,
    seed: u64,
    agents: Vec<Agent>,
}

impl TestWorld {
    /// A 50 × 50 m field with no agents and no separation.
    pub fn new() -> TestWorld {
        TestWorld {
            setup: Setup {
                bounds: Bounds {
                    width: 50.0,
                    height: 50.0,
                },
                population: Population { count: 0 },
                wander: WanderTuning {
                    speed: 1.0,
                    turn_rate: 1.0,
                    edge_margin: 5.0,
                },
                separation: SeparationTuning {
                    radius: 0.0,
                    strength: 0.0,
                },
                spatial_cell_size: 4.0,
            },
            seed: 1,
            agents: Vec::new(),
        }
    }

    pub fn bounds(mut self, width: Scalar, height: Scalar) -> TestWorld {
        self.setup.bounds = Bounds { width, height };
        self
    }

    pub fn agent(mut self, side: Side, pos: Vec2) -> TestWorld {
        self.agents.push(Agent::new(side, pos, 0.0));
        self
    }

    pub fn build(self) -> World {
        let mut w = World::new(&self.setup, self.seed);
        for agent in self.agents {
            w.agents.spawn(agent);
        }
        w.spatial.rebuild(w.agents.positions());
        w
    }
}
