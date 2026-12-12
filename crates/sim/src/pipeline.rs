//! The tick, in order. This file is the table of contents of the game:
//! a new system is a new module plus one line here.

use crate::orders::Command;
use crate::output::TickOutput;
use crate::profile;
use crate::world::World;
use crate::{
    abilities, ai, air, behavior, combat, construction, demolition, forces, map, mission, morale,
    movement, objectives, orders, output, record, supplies, territory, vision,
};

#[allow(clippy::too_many_lines)] // one call per system, in order: the table of contents
pub fn step(w: &mut World, commands: &[Command]) -> TickOutput {
    // Once the battle is decided the world stops: every command is rejected, and the clock
    // stands still (plan M10, Decision 3).
    if w.phase.resolved() {
        apply_orders(w, commands, &[]);
        return output::collect(&mut w.events, &w.vision, &w.map, &w.mission);
    }
    // The commander reads last tick's world, through its side's fog, as the player would.
    profile::span!("ai::decide", {
        ai::decide(
            &mut w.commander,
            &ai::Reads {
                forces: &w.forces,
                combat: &w.combat,
                rosters: &w.rosters,
                zones: &w.zones,
                vision: &w.vision,
                territory: &w.territory,
                map: &w.map,
                mission: &w.mission,
                content: &w.content,
                abilities: &w.abilities,
                phase: w.phase,
                waves: w.waves,
                clock: w.clock,
            },
            &mut w.events.commander,
            &mut w.events.out,
        );
    });
    let decided: Vec<Command> = w.events.commander.drain().collect();
    // Orders and states before this tick changes them: a squad whose change steers at once.
    let before = behavior::Intents::of(&w.forces.squads);
    profile::span!("orders::apply", apply_orders(w, commands, &decided));
    profile::span!("mission::start_assault", {
        mission::start_assault(
            &mut w.phase,
            &w.events.start_assault,
            w.clock,
            &mission::DefenseReads {
                side: w.mission.player,
                zones: &w.zones,
                squads: &w.forces.squads,
                rosters: &w.rosters,
                deploying: &w.events.deploy,
                map: &w.map,
                content: &w.content,
                sold: &w.mission.structures,
            },
            &mut w.events.out,
        );
    });
    // A strike cast this tick does its beats due at 0 now. Impacts are blasts for
    // `combat::explode`; reveals are effects for `vision`. A beat's carrier is as last
    // tick's flight and fire left it; a `largest` impact aims at what its side saw last tick.
    profile::span!("abilities::run", {
        abilities::run(
            &mut w.abilities,
            &mut w.effects,
            &w.content,
            w.map.structures(),
            &w.air,
            &abilities::Sighting {
                forces: &w.forces,
                vision: &w.vision,
                content: &w.content,
            },
            w.territory.momentum(),
            w.clock,
            &w.events.cast,
            &mut w.rng,
            &mut abilities::RunOut {
                launches: &mut w.events.launches,
                handling: &mut w.events.handling,
                explosions: &mut w.events.explosions,
                embarks: &mut w.events.embarks,
                landings: &mut w.events.landings,
                out: &mut w.events.out,
            },
        );
    });
    // Right after the strikes: this tick's carriers take off, a munition whose strike found
    // its vehicle dives, the rest fly on, the downed whose fall is over crash (blasts for
    // `combat::explode`), and those on patrol fire: fighters at aircraft (hits for
    // `air::apply_hits`), gunships at the ground (hits for `forces::apply_hits`).
    profile::span!("air::fly", {
        air::fly(
            &mut w.air,
            &air::FlyReads {
                abilities: &w.abilities,
                content: &w.content,
                forces: &w.forces,
                vision: &w.vision,
                map: &w.map,
                clock: w.clock,
                launches: &w.events.launches,
                handling: &w.events.handling,
            },
            &mut air::FlyOut {
                rng: &mut w.rng,
                explosions: &mut w.events.explosions,
                hits: &mut w.events.hits,
                air_hits: &mut w.events.air_hits,
                landings: &mut w.events.landings,
                out: &mut w.events.out,
            },
        );
    });
    // Right after the flight: the squads its helicopters let out (or lost), and the
    // paratroopers, are where the aircraft were this tick.
    profile::span!("forces::land", {
        forces::land(
            &mut w.forces,
            &w.events.landings,
            &forces::LandReads {
                content: &w.content,
                map: &w.map,
                mission: &w.mission,
                clock: w.clock,
            },
            &mut forces::LandOut {
                rng: &mut w.rng,
                out: &mut w.events.out,
            },
        );
    });
    // Last tick's territory and fog: the momentum, the fronts' sectors, and the forward
    // sectors waves may arrive at unseen.
    profile::span!("mission::reinforce", {
        let route = w.commander.route(w.waves);
        mission::reinforce(
            &mut w.waves,
            &mut w.fronts,
            &mission::Ground {
                phase: w.phase,
                route,
                clock: w.clock,
                mission: &w.mission,
                territory: &w.territory,
                vision: &w.vision,
                content: &w.content,
                map: &w.map,
            },
            &mut w.rng,
            &mut w.forces,
            &mut w.events.out,
        );
    });
    profile::span!("forces::deploy", {
        forces::deploy(
            &w.events.deploy,
            &forces::DeployReads {
                zones: &w.zones,
                content: &w.content,
                map: &w.map,
                home: &w.mission.home,
            },
            &mut w.rng,
            &mut w.forces,
            &mut w.events.out,
        );
    });
    // Mines read the positions from the start of the tick, like fire and blasts.
    profile::span!("combat::mines", {
        combat::mines(
            &w.map,
            &w.forces,
            &w.spatial,
            &w.content,
            &mut w.rng,
            &mut w.events.explosions,
            &mut w.events.mine_spent,
        );
    });
    // A vehicle on barbed wire flattens it; positions from the start of the tick, as mines.
    profile::span!("map::crush", {
        map::crush(&w.map, &w.forces, &w.content, &mut w.events.clear);
    });
    // Before building, so the work is raised this tick; the engineers stand where the last
    // tick's movement left them.
    profile::span!("construction::work", {
        construction::work(
            &construction::Reads {
                squads: &w.forces.squads,
                rosters: &w.rosters,
                agents: &w.forces.agents,
                map: &w.map,
                content: &w.content,
                phase: w.phase,
            },
            &mut w.events.work,
        );
    });
    profile::span!("map::build", {
        map::build(
            &mut w.map,
            &w.content,
            &w.events.build,
            &w.events.clear,
            &w.events.work,
            &w.events.mine_spent,
            &mut w.events.map_changed,
        );
    });
    // After the abilities and mines, so their blasts wear buildings and structures down this
    // tick. Before vision, so a building blown this tick stops blocking sight this tick.
    profile::span!("map::demolish", {
        map::demolish(
            &mut w.map,
            &w.content,
            &w.events.demolish,
            &mut w.events.map_changed,
            &mut w.events.explosions,
            &mut w.events.collapses,
            &mut w.events.out,
        );
    });
    profile::span!("vision::update", {
        vision::update(
            &mut w.vision,
            &w.map,
            &w.forces.squads,
            &w.forces.agents,
            &w.rosters,
            &w.behavior.stances,
            &w.content,
            &w.effects,
            &w.events.map_changed,
            w.clock,
        );
    });
    // The aircraft where `air::fly` put them this tick, from the squads where last tick left
    // them and the radars that stand.
    profile::span!("vision::track", {
        vision::track(
            &mut w.vision,
            &w.air,
            &w.map,
            &w.forces.squads,
            &w.rosters,
            &w.content,
            &mut w.events.out,
        );
    });
    // Where moving squads stop and holders stand: slots and shares, once for the three
    // behavior systems below. After the map's changes, which move slots off new walls.
    let mut arrivals = profile::span!("behavior::arrivals", {
        behavior::Arrivals::new(&w.forces.squads, &bearings_of(w))
    });
    // Before the flow fields, so a squad that breaks gets its rally field this tick. It
    // reads last tick's candidates and rosters.
    profile::span!("behavior::update_squads", {
        behavior::update_squads(
            &mut w.forces.squads,
            &behavior::Reads {
                arrivals: &arrivals,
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
    });
    // A squad that broke or rallied heads somewhere else now.
    profile::span!("behavior::arrivals", {
        arrivals.refresh(&w.forces.squads, &bearings_of(w));
    });
    // Who steers and picks a stance this tick: out of contact, a share of the soldiers.
    let cadence = profile::span!("behavior::cadence", {
        behavior::Cadence::new(&w.forces.squads, &before, &w.rosters, &w.content, w.clock)
    });
    profile::span!("behavior::update_agents", {
        behavior::update_agents(
            &mut w.behavior.stances,
            &w.forces,
            &w.rosters,
            &w.combat,
            &w.map,
            &w.content,
            &w.zones,
            &arrivals,
            &cadence,
            &w.mission.home,
        );
    });
    profile::span!("movement::flow_fields::update", {
        movement::flow_fields::update(
            &mut w.flow_fields,
            &w.map,
            &w.content,
            &w.forces,
            &w.mission.home,
            &w.zones,
            &w.events.map_changed,
        );
    });
    profile::span!("behavior::steer", {
        behavior::steer(
            &mut w.forces.agents,
            &w.forces.squads,
            &w.behavior.stances,
            &w.flow_fields,
            &w.map,
            &w.content,
            &w.mission.home,
            &w.zones,
            &arrivals,
            &cadence,
        );
    });
    // Fire and blasts read the positions from the start of the tick, like the spatial hash.
    profile::span!("combat::fire", {
        combat::fire(
            &mut w.combat,
            &w.forces,
            &w.rosters,
            &w.map,
            &w.vision,
            &w.air,
            &w.content,
            w.clock,
            &mut w.rng,
            &mut w.events.hits,
            &mut w.events.air_hits,
            &mut w.events.fired,
            &mut w.events.explosions,
            &mut w.events.out,
        );
    });
    // Right after fire, so this tick's shots show at the next swap.
    profile::span!("vision::flash", {
        vision::flash(&mut w.vision, &w.events.fired, &w.content, w.clock);
    });
    profile::span!("combat::explode", {
        combat::explode(
            &w.spatial,
            &w.map,
            &w.content,
            &w.events.explosions,
            &w.events.collapses,
            &mut w.events.hits,
            &mut w.events.out,
        );
    });
    // After fire: AA's hits this tick shoot aircraft down.
    profile::span!("air::apply_hits", {
        air::apply_hits(
            &mut w.air,
            &w.content,
            w.clock,
            &w.events.air_hits,
            &mut w.events.out,
        );
    });
    profile::span!("forces::apply_hits", {
        forces::apply_hits(
            &mut w.forces.agents,
            &w.content,
            &w.events.hits,
            &mut w.events.deaths,
        );
    });
    profile::span!("morale::update", {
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
    });
    profile::span!("forces::despawn_dead", {
        forces::despawn_dead(
            &mut w.forces,
            &w.events.deaths,
            &w.events.withdraw,
            &mut w.events.out,
        );
    });
    // The bounties of everyone who died this tick, on the ground or aboard a helicopter.
    profile::span!("supplies::earn", {
        supplies::earn(&mut w.supplies, &w.events.out, &w.content, &w.mission);
    });
    // With the dead gone, and after this tick's fire at their helicopter: a lifted squad's
    // soldiers leave the map and are aboard.
    profile::span!("forces::embark", {
        forces::embark(
            &mut w.forces,
            &w.air,
            &w.events.embarks,
            &mut w.events.boarded,
        );
        air::load(&mut w.air, &w.events.boarded);
    });
    profile::span!("movement::move_agents", {
        movement::move_agents(
            &mut w.forces.agents,
            &w.forces.squads,
            &w.behavior.stances,
            &w.spatial,
            &w.flow_fields,
            &w.map,
            &w.content,
        );
    });
    // After movement, so presence counts where soldiers are now.
    profile::span!("territory::update", {
        territory::update(
            &mut w.territory,
            &w.forces,
            &w.map,
            &w.content,
            w.clock,
            &w.events.map_changed,
            &mut w.events.out,
        );
    });
    // After movement, so the work counts where the engineers stand now.
    profile::span!("demolition::wire", {
        demolition::wire(
            &mut w.charges,
            &demolition::Reads {
                squads: &w.forces.squads,
                rosters: &w.rosters,
                agents: &w.forces.agents,
                map: &w.map,
                content: &w.content,
                phase: w.phase,
            },
            &mut w.events.out,
        );
    });
    // After every system that reports.
    profile::span!("record::note", {
        record::note(
            &mut w.record,
            &w.events.out,
            &record::Reads {
                mission: &w.mission,
                content: &w.content,
                forces: &w.forces,
                map: &w.map,
                clock: w.clock,
                playing: w.commander.playing(),
            },
        );
    });
    // This tick's territory: a sector taken this tick is lost this tick.
    profile::span!("objectives::judge", {
        objectives::judge(
            &objectives::Reads {
                mission: &w.mission,
                phase: w.phase,
                territory: &w.territory,
                squads: &w.forces.squads,
                map: &w.map,
                content: &w.content,
                waves: w.waves,
                clock: w.clock,
            },
            &mut w.events.verdicts,
        );
    });
    profile::span!("mission::resolve", {
        mission::resolve(
            &mut w.phase,
            &w.events.verdicts,
            &mission::ResolveReads {
                mission: &w.mission,
                record: &w.record,
                territory: &w.territory,
                forces: &w.forces,
                map: &w.map,
                supplies: &w.supplies,
                clock: w.clock,
            },
            &mut w.events.out,
        );
    });

    profile::span!(
        "spatial::rebuild",
        w.spatial.rebuild(w.forces.bodies(&w.content))
    );
    profile::span!("rosters::rebuild", w.rosters.rebuild(&w.forces.agents));
    w.clock = w.clock.next();
    profile::span!("output::collect", {
        output::collect(&mut w.events, &w.vision, &w.map, &w.mission)
    })
}

/// What `Arrivals` reads besides the squads.
fn bearings_of(w: &World) -> behavior::Bearings<'_> {
    behavior::Bearings {
        home: &w.mission.home,
        zones: &w.zones,
        rosters: &w.rosters,
        content: &w.content,
        map: &w.map,
    }
}

/// The player's commands as the player's side, then the commander's as the other.
fn apply_orders(w: &mut World, commands: &[Command], decided: &[Command]) {
    let reads = orders::Reads {
        content: &w.content,
        map: &w.map,
        mission: &w.mission,
        phase: w.phase,
        abilities: &w.abilities,
        momentum: w.territory.momentum(),
        charges: &w.charges,
        clock: w.clock,
        rosters: &w.rosters,
        territory: &w.territory,
    };
    let mut writes = orders::Writes {
        squads: &mut w.forces.squads,
        zones: &mut w.zones,
        supplies: &mut w.supplies,
        events: &mut w.events,
    };
    orders::apply(commands, w.mission.player, &reads, &mut writes);
    orders::apply(decided, w.mission.player.other(), &reads, &mut writes);
}
