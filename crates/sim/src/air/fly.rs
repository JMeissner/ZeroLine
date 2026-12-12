//! One tick of flight: launch this tick's carriers, turn a loitering munition whose strike
//! has found its vehicle into its dive, send a helicopter home or let its squad out (plan
//! M22), move every aircraft along its flight, crash the downed whose fall is over, let go of
//! the done, and let the patrolling fire (plans M21, M22).

use crate::abilities::{Abilities, Dive, Strike};
use crate::air::flight::{Flight, Pose};
use crate::air::{Air, Aircraft, Cargo, Duty, patrol};
use crate::content::{Ability, Content};
use crate::core::clock::Tick;
use crate::core::events::{
    AirHit, Blast, BlastArea, Boarded, EventQueue, Explosion, Handling, Hit, Landing, Launch,
};
use crate::core::ids::StrikeId;
use crate::core::rng::Rng;
use crate::forces::Forces;
use crate::map::Map;
use crate::output::PresentationEvent;
use crate::vision::Vision;

/// What flight reads besides the aircraft.
#[derive(Clone, Copy)]
pub struct FlyReads<'a> {
    pub abilities: &'a Abilities,
    pub content: &'a Content,
    /// The soldiers a munition dives on and a gunship fires at, and what each side sees.
    pub forces: &'a Forces,
    pub vision: &'a Vision,
    pub map: &'a Map,
    pub clock: Tick,
    pub launches: &'a EventQueue<Launch>,
    pub handling: &'a EventQueue<Handling>,
}

/// What flight writes besides the aircraft: crash blasts, the hits of fighters and gunships,
/// the soldiers it lets out (or loses), and presentation.
pub struct FlyOut<'a> {
    pub rng: &'a mut Rng,
    pub explosions: &'a mut EventQueue<Explosion>,
    pub hits: &'a mut EventQueue<Hit>,
    pub air_hits: &'a mut EventQueue<AirHit>,
    pub landings: &'a mut EventQueue<Landing>,
    pub out: &'a mut EventQueue<PresentationEvent>,
}

/// Launches the carriers of each strike started this tick (one per its ability's carrier
/// `count`, side by side), turns each carrier of a strike that has dived into its dive (its
/// end following the vehicle), does what the lifts ask of their helicopters, then moves every
/// aircraft to its pose at the clock. One whose fall is over crashes: its kind's `crash` blast
/// where it lands (none for a drone), and `AircraftCrashed`; whoever rode in it is lost. One
/// done (home, past the map's edge after its run, spent, crashed) is gone. Then the patrolling
/// fire (`patrol::fire`).
pub fn fly(air: &mut Air, r: &FlyReads<'_>, w: &mut FlyOut<'_>) {
    let bounds = r.map.bounds();
    let fall = r.content.air().fall;
    for launch in r.launches {
        if let Some(strike) = r.abilities.strike(launch.strike) {
            take_off(air, launch.strike, strike, r);
        }
    }
    dive(air, r);
    for order in r.handling {
        handle(air, *order, r.clock, w);
    }
    air.aircraft
        .retain(|_, a| match a.flight.pose(r.clock, bounds, fall) {
            Pose::At { pos, heading } => {
                a.pos = pos;
                a.heading = heading;
                true
            }
            Pose::Done => {
                if a.falling() {
                    crash(a, r.content, w);
                }
                false
            }
        });
    patrol::fire(air, r, w);
}

/// Puts the squads that boarded this tick aboard their helicopters.
pub fn load(air: &mut Air, boarded: &EventQueue<Boarded>) {
    for b in boarded {
        if let Some(a) = air.aircraft.get_mut(b.aircraft) {
            a.cargo = Cargo::Squad {
                squad: b.squad,
                riders: b.riders.clone(),
            };
        }
    }
}

/// `strike`'s carriers, each where its flight starts.
fn take_off(air: &mut Air, id: StrikeId, strike: &Strike, r: &FlyReads<'_>) {
    let ability = r.content.ability(strike.ability);
    let Some(carrier) = ability.carrier else {
        return;
    };
    let kind = r.content.aircraft(carrier.aircraft);
    let bounds = r.map.bounds();
    for k in 0..carrier.count {
        let flight = Flight::launch(strike, ability, k, carrier.count, kind, bounds);
        let (pos, heading) = match flight.pose(r.clock, bounds, r.content.air().fall) {
            Pose::At { pos, heading } => (pos, heading),
            Pose::Done => continue,
        };
        air.aircraft.insert(Aircraft {
            side: strike.side,
            def: carrier.aircraft,
            strike: id,
            carrier: k,
            health: kind.health,
            pos,
            heading,
            flight,
            duty: duty(strike, ability, kind),
            cargo: Cargo::Empty,
        });
    }
}

/// Turns each carrier of a strike that has dived into its dive, or moves its dive's end to
/// where the vehicle is now.
fn dive(air: &mut Air, r: &FlyReads<'_>) {
    for (_, a) in &mut air.aircraft {
        if a.falling() {
            continue;
        }
        let Some(Dive::On {
            agent,
            at,
            began,
            lands,
        }) = r.abilities.strike(a.strike).map(|s| s.dive)
        else {
            continue;
        };
        let to = r.forces.agents.get(agent).map_or(at, |g| g.pos);
        match &mut a.flight {
            Flight::Orbit { .. } => {
                a.flight = Flight::Dive {
                    from: a.pos,
                    to,
                    began,
                    lands,
                };
            }
            Flight::Dive { to: end, .. } => *end = to,
            Flight::Run { .. }
            | Flight::Missile { .. }
            | Flight::Stops { .. }
            | Flight::Falling { .. } => {}
        }
    }
}

/// What a lift asks of its helicopter (plan M22), if it still flies.
fn handle(air: &mut Air, order: Handling, clock: Tick, w: &mut FlyOut<'_>) {
    let (Handling::Recall { aircraft } | Handling::SetDown { aircraft, .. }) = order;
    let Some(a) = air.aircraft.get_mut(aircraft).filter(|a| !a.falling()) else {
        return;
    };
    match order {
        Handling::Recall { .. } => a.flight = a.flight.clone().recalled(clock, a.pos),
        Handling::SetDown { at, .. } => {
            if let Cargo::Squad { squad, riders } = std::mem::take(&mut a.cargo) {
                w.landings.push(Landing::SetDown { squad, riders, at });
            }
        }
    }
}

/// What a carrier of `strike` does on its own: an armed one of a strike that patrols fires
/// at the enemy over (or on) the target while on station; any other only carries.
fn duty(strike: &Strike, ability: &Ability, kind: &crate::content::Aircraft) -> Duty {
    let station = ability.station();
    match (ability.patrols(), kind.weapon, station) {
        (true, Some(_), Some(station)) => {
            let from = strike.start(ability) + station.at;
            Duty::Patrol {
                center: strike.center(ability),
                radius: ability.reach(),
                from,
                until: from + station.lasts,
                next_shot: from,
            }
        }
        _ => Duty::Carry,
    }
}

/// A downed aircraft hits the ground where it is, with whoever rides in it.
fn crash(a: &mut Aircraft, content: &Content, w: &mut FlyOut<'_>) {
    let crash = Blast::Crash {
        aircraft: a.def.0,
        side: a.side,
    };
    if let Some(c) = content.aircraft(a.def).crash {
        w.explosions.push(Explosion {
            area: BlastArea::Circle {
                at: a.pos,
                radius: c.radius,
            },
            damage: c.damage,
            suppression: c.suppression,
            structure_damage: 0.0,
            from: crash,
        });
    }
    w.out.push(PresentationEvent::AircraftCrashed {
        at: a.pos,
        heading: a.heading,
        aircraft: a.def.0,
        side: a.side,
    });
    if let Cargo::Squad { squad, riders } = std::mem::take(&mut a.cargo) {
        w.landings.push(Landing::Lost {
            squad,
            riders,
            at: a.pos,
            heading: a.heading,
            crash,
        });
    }
}
