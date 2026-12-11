//! One tick of flight: launch this tick's carriers, move every aircraft along its flight,
//! crash the downed whose fall is over, and let go of the done.

use crate::abilities::Abilities;
use crate::air::flight::{Flight, Pose};
use crate::air::{Air, Aircraft};
use crate::content::Content;
use crate::core::clock::Tick;
use crate::core::events::{Blast, BlastArea, EventQueue, Explosion, Launch};
use crate::core::math::Bounds;
use crate::output::PresentationEvent;

/// Launches the carriers of each strike started this tick (one per its ability's carrier
/// `count`, side by side), then moves every aircraft to its pose at `clock`. One whose fall
/// is over crashes: its kind's `crash` blast where it lands (none for a drone), and
/// `AircraftCrashed`. One done (home, past the map's edge after its run, crashed) is gone.
#[allow(clippy::too_many_arguments)] // the stores flight reads, spelled out
pub fn fly(
    air: &mut Air,
    abilities: &Abilities,
    content: &Content,
    bounds: Bounds,
    clock: Tick,
    launches: &EventQueue<Launch>,
    explosions: &mut EventQueue<Explosion>,
    out: &mut EventQueue<PresentationEvent>,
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
            let flight = Flight::launch(strike, ability, k, carrier.count, kind.speed, bounds);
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
            });
        }
    }
    let fall = content.air().fall;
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
