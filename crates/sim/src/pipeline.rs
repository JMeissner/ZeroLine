//! The tick, in order. This file is the table of contents of the game:
//! a new system is a new module plus one line here.

use crate::world::World;
use crate::{behavior, movement};

pub fn step(w: &mut World) {
    let bounds = w.map.bounds();
    behavior::wander(&mut w.agents, &bounds, &w.wander, &mut w.rng);
    movement::move_agents(&mut w.agents, &w.spatial, &bounds, &w.separation);

    w.spatial.rebuild(w.agents.positions());
    w.clock = w.clock.next();
}
