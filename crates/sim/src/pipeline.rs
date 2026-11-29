//! The tick, in order. This file is the table of contents of the game:
//! a new system is a new module plus one line here.

use crate::orders::Command;
use crate::output::TickOutput;
use crate::world::World;
use crate::{behavior, map, movement, orders, output};

pub fn step(w: &mut World, commands: &[Command]) -> TickOutput {
    orders::apply(
        commands,
        &w.content,
        &w.map,
        &mut w.forces.squads,
        &mut w.events,
    );
    map::demolish(
        &mut w.map,
        &w.events.demolish,
        &mut w.events.map_changed,
        &mut w.events.out,
    );
    movement::flow_fields::update(
        &mut w.flow_fields,
        &w.map,
        &w.content,
        &w.forces.squads,
        &w.events.map_changed,
    );
    behavior::steer(
        &mut w.forces.agents,
        &w.forces.squads,
        &w.flow_fields,
        &w.map,
        &w.content,
    );
    movement::move_agents(
        &mut w.forces.agents,
        &w.forces.squads,
        &w.spatial,
        &w.flow_fields,
        &w.map,
        &w.content,
    );

    w.spatial.rebuild(w.forces.bodies(&w.content));
    w.clock = w.clock.next();
    output::collect(&mut w.events)
}
