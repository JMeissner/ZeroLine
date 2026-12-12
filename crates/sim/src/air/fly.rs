//! One tick of flight: launch this tick's carriers, turn a loitering munition whose strike
//! has found its vehicle into its dive, move every aircraft along its flight, crash the
//! downed whose fall is over, let go of the done, and let the patrolling fire (plan M21).

use crate::abilities::{Abilities, Dive, Strike};
use crate::air::flight::{Flight, Pose};
use crate::air::{Air, Aircraft, Duty, patrol};
use crate::content::{Ability, Content};
use crate::core::clock::Tick;
use crate::core::events::{AirHit, Blast, BlastArea, EventQueue, Explosion, Launch};
use crate::core::math::Bounds;
use crate::core::rng::Rng;
use crate::forces::Agents;
use crate::output::PresentationEvent;

/// What flight writes besides the aircraft: crash blasts, fighters' hits and presentation.
pub struct FlyOut<'a> {
    pub rng: &'a mut Rng,
    pub explosions: &'a mut EventQueue<Explosion>,
    pub air_hits: &'a mut EventQueue<AirHit>,
    pub out: &'a mut EventQueue<PresentationEvent>,
}

/// Launches the carriers of each strike started this tick (one per its ability's carrier
/// `count`, side by side), turns each carrier of a strike that has dived into its dive (its
/// end following the vehicle), then moves every aircraft to its pose at `clock`. One whose
/// fall is over crashes: its kind's `crash` blast where it lands (none for a drone), and
/// `AircraftCrashed`. One done (home, past the map's edge after its run, spent, crashed) is
/// gone. Then the patrolling fire (`patrol::fire`).
#[allow(clippy::too_many_arguments)] // the stores flight reads, spelled out
pub fn fly(
    air: &mut Air,
    abilities: &Abilities,
    content: &Content,
    agents: &Agents,
    bounds: Bounds,
    clock: Tick,
    launches: &EventQueue<Launch>,
    w: &mut FlyOut<'_>,
) {
    for launch in launches {
        let Some(strike) = abilities.strike(launch.strike) else {
            continue;
        };
        let ability = content.ability(strike.ability);
        let Some(carrier) = ability.carrier else {
            continue;
        };
        let kind = content.aircraft(carrier.aircraft);
        for k in 0..carrier.count {
            let flight = Flight::launch(strike, ability, k, carrier.count, kind, bounds);
            let (pos, heading) = match flight.pose(clock, bounds, content.air().fall) {
                Pose::At { pos, heading } => (pos, heading),
                Pose::Done => continue,
            };
            air.aircraft.insert(Aircraft {
                side: strike.side,
                def: carrier.aircraft,
                strike: launch.strike,
                carrier: k,
                health: kind.health,
                pos,
                heading,
                flight,
                duty: duty(strike, ability, kind),
            });
        }
    }
    for (_, a) in &mut air.aircraft {
        if a.falling() {
            continue;
        }
        let Some(Dive::On {
            agent,
            at,
            began,
            lands,
        }) = abilities.strike(a.strike).map(|s| s.dive)
        else {
            continue;
        };
        let to = agents.get(agent).map_or(at, |g| g.pos);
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
            Flight::Run { .. } | Flight::Missile { .. } | Flight::Falling { .. } => {}
        }
    }
    let fall = content.air().fall;
    let FlyOut {
        rng,
        explosions,
        air_hits,
        out,
    } = w;
    air.aircraft
        .retain(|_, a| match a.flight.pose(clock, bounds, fall) {
            Pose::At { pos, heading } => {
                a.pos = pos;
                a.heading = heading;
                true
            }
            Pose::Done => {
                if a.falling() {
                    crash(a, content, explosions, out);
                }
                false
            }
        });
    patrol::fire(air, content, clock, rng, air_hits, out);
}

/// What a carrier of `strike` does on its own: an armed one of a strike that patrols fires
/// at enemy aircraft over the target while on station; any other only carries.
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

/// A downed aircraft hits the ground where it is.
fn crash(
    a: &Aircraft,
    content: &Content,
    explosions: &mut EventQueue<Explosion>,
    out: &mut EventQueue<PresentationEvent>,
) {
    if let Some(c) = content.aircraft(a.def).crash {
        explosions.push(Explosion {
            area: BlastArea::Circle {
                at: a.pos,
                radius: c.radius,
            },
            damage: c.damage,
            suppression: c.suppression,
            structure_damage: 0.0,
            from: Blast::Crash {
                aircraft: a.def.0,
                side: a.side,
            },
        });
    }
    out.push(PresentationEvent::AircraftCrashed {
        at: a.pos,
        heading: a.heading,
        aircraft: a.def.0,
        side: a.side,
    });
}
