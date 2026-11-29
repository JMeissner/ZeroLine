//! The tick, in order. This file is the table of contents of the game:
//! a new system is a new module plus one line here.

use crate::orders::Command;
use crate::output::TickOutput;
use crate::world::World;
use crate::{behavior, combat, forces, map, morale, movement, orders, output, vision};

#[allow(clippy::too_many_lines)] // one call per system, in order: the table of contents
pub fn step(w: &mut World, commands: &[Command]) -> TickOutput {
    orders::apply(
        commands,
        &w.content,
        &w.map,
        &mut w.forces.squads,
        &mut w.events,
    );
    // Before vision, so a building blown this tick stops blocking sight this tick.
    map::demolish(
        &mut w.map,
        &w.content,
        &w.events.demolish,
        &mut w.events.map_changed,
        &mut w.events.explosions,
        &mut w.events.out,
    );
    vision::update(
        &mut w.vision,
        &w.map,
        &w.forces.squads,
        &w.rosters,
        &w.behavior.stances,
        &w.content,
        &w.events.map_changed,
        w.clock,
    );
    // Before the flow fields, so a squad that breaks gets its rally field this tick. It
    // reads last tick's candidates and rosters.
    behavior::update_squads(
        &mut w.forces.squads,
        &behavior::Reads {
            rosters: &w.rosters,
            combat: &w.combat,
            stances: &w.behavior.stances,
            map: &w.map,
            content: &w.content,
            rally: &w.rally,
            clock: w.clock,
        },
        &mut w.events.broke,
        &mut w.events.out,
    );
    behavior::update_agents(
        &mut w.behavior.stances,
        &w.forces,
        &w.rosters,
        &w.combat,
        &w.map,
        &w.content,
    );
    movement::flow_fields::update(
        &mut w.flow_fields,
        &w.map,
        &w.content,
        &w.forces.squads,
        &w.rally,
        &w.events.map_changed,
    );
    behavior::steer(
        &mut w.forces.agents,
        &w.forces.squads,
        &w.behavior.stances,
        &w.flow_fields,
        &w.map,
        &w.content,
        &w.rally,
    );
    // Fire and blasts read the positions from the start of the tick, like the spatial hash.
    combat::fire(
        &mut w.combat,
        &w.forces,
        &w.rosters,
        &w.map,
        &w.vision,
        &w.content,
        w.clock,
        &mut w.rng,
        &mut w.events.hits,
        &mut w.events.out,
    );
    combat::explode(
        &w.spatial,
        &w.events.explosions,
        &mut w.events.hits,
        &mut w.events.out,
    );
    forces::apply_hits(
        &mut w.forces.agents,
        &w.content,
        &w.events.hits,
        &mut w.events.deaths,
    );
    morale::update(
        &mut w.forces.squads,
        &w.rosters,
        &w.behavior.stances,
        &w.combat,
        &w.content,
        &w.events.deaths,
        &w.events.broke,
    );
    forces::despawn_dead(&mut w.forces, &w.events.deaths, &mut w.events.out);
    movement::move_agents(
        &mut w.forces.agents,
        &w.forces.squads,
        &w.behavior.stances,
        &w.spatial,
        &w.flow_fields,
        &w.map,
        &w.content,
    );

    w.spatial.rebuild(w.forces.bodies(&w.content));
    w.rosters.rebuild(&w.forces.agents);
    w.clock = w.clock.next();
    output::collect(&mut w.events)
}
