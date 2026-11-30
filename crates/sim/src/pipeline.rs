//! The tick, in order. This file is the table of contents of the game:
//! a new system is a new module plus one line here.

use crate::orders::Command;
use crate::output::TickOutput;
use crate::world::World;
use crate::{
    abilities, ai, behavior, combat, economy, forces, map, mission, morale, movement, orders,
    output, territory, vision,
};

#[allow(clippy::too_many_lines)] // one call per system, in order: the table of contents
pub fn step(w: &mut World, commands: &[Command]) -> TickOutput {
    // The commander reads last tick's world, through its side's fog, as the player would.
    ai::decide(
        &mut w.commander,
        &ai::Reads {
            forces: &w.forces,
            rosters: &w.rosters,
            zones: &w.zones,
            vision: &w.vision,
            territory: &w.territory,
            map: &w.map,
            mission: &w.mission,
            content: &w.content,
            economy: &w.economy,
            abilities: &w.abilities,
            phase: w.phase,
            waves: w.waves,
            clock: w.clock,
        },
        &mut w.events.commander,
        &mut w.events.out,
    );
    let decided: Vec<Command> = w.events.commander.drain().collect();
    let reads = orders::Reads {
        content: &w.content,
        map: &w.map,
        mission: &w.mission,
        phase: w.phase,
        abilities: &w.abilities,
        momentum: w.territory.momentum(),
        clock: w.clock,
    };
    let mut writes = orders::Writes {
        squads: &mut w.forces.squads,
        zones: &mut w.zones,
        economy: &mut w.economy,
        events: &mut w.events,
    };
    // The player's commands as the player's side, then the commander's as the other.
    orders::apply(commands, w.mission.player, &reads, &mut writes);
    orders::apply(&decided, w.mission.player.other(), &reads, &mut writes);
    mission::start_assault(
        &mut w.phase,
        &w.events.start_assault,
        w.clock,
        &mut w.events.out,
    );
    economy::accrue(&mut w.economy, &w.mission, w.phase);
    // A strike cast this tick does its beats due at 0 now. Impacts are blasts for
    // `combat::explode`; reveals are effects for `vision`.
    abilities::run(
        &mut w.abilities,
        &mut w.effects,
        &w.content,
        w.territory.momentum(),
        w.clock,
        &w.events.cast,
        &mut w.rng,
        &mut w.events.explosions,
        &mut w.events.out,
    );
    // Last tick's territory: the momentum, and the forward sectors waves may arrive at.
    mission::reinforce(
        &mut w.waves,
        w.phase,
        &w.mission,
        &w.territory,
        &w.content,
        &w.map,
        w.clock,
        &mut w.rng,
        &mut w.forces,
        &mut w.events.out,
    );
    forces::deploy(
        &w.events.deploy,
        &w.zones,
        &w.content,
        &w.map,
        &mut w.rng,
        &mut w.forces,
    );
    // Mines read the positions from the start of the tick, like fire and blasts.
    combat::mines(
        &w.map,
        &w.forces,
        &w.spatial,
        &w.content,
        &mut w.rng,
        &mut w.events.explosions,
        &mut w.events.mine_spent,
    );
    map::build(
        &mut w.map,
        &w.content,
        &w.events.build,
        &w.events.clear,
        &w.events.mine_spent,
        &mut w.events.map_changed,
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
        &w.effects,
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
            home: &w.mission.home,
            zones: &w.zones,
            territory: &w.territory,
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
        &w.zones,
    );
    movement::flow_fields::update(
        &mut w.flow_fields,
        &w.map,
        &w.content,
        &w.forces.squads,
        &w.mission.home,
        &w.zones,
        &w.events.map_changed,
    );
    behavior::steer(
        &mut w.forces.agents,
        &w.forces.squads,
        &w.behavior.stances,
        &w.flow_fields,
        &w.map,
        &w.content,
        &w.mission.home,
        &w.zones,
        &w.rosters,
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
        &w.territory,
        &w.map,
        &w.content,
        &w.events.deaths,
        &w.events.broke,
    );
    forces::despawn_dead(
        &mut w.forces,
        &w.events.deaths,
        &w.events.withdraw,
        &mut w.events.out,
    );
    movement::move_agents(
        &mut w.forces.agents,
        &w.forces.squads,
        &w.behavior.stances,
        &w.spatial,
        &w.flow_fields,
        &w.map,
        &w.content,
    );
    // After movement, so presence counts where soldiers are now.
    territory::update(
        &mut w.territory,
        &w.forces,
        &w.map,
        &w.content,
        w.clock,
        &w.events.map_changed,
        &mut w.events.out,
    );

    w.spatial.rebuild(w.forces.bodies(&w.content));
    w.rosters.rebuild(&w.forces.agents);
    w.clock = w.clock.next();
    output::collect(&mut w.events, &w.vision, &w.map, &w.mission)
}
