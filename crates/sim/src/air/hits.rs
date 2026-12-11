//! AA's hits on aircraft: each takes its damage off the aircraft's health, in the order they
//! were fired; at none left it's shot down and starts to fall (`AircraftDowned`).

use crate::air::{Air, Flight};
use crate::content::Content;
use crate::core::clock::Tick;
use crate::core::events::{AirHit, EventQueue};
use crate::output::PresentationEvent;

pub fn apply_hits(
    air: &mut Air,
    content: &Content,
    clock: Tick,
    hits: &EventQueue<AirHit>,
    out: &mut EventQueue<PresentationEvent>,
) {
    for hit in hits {
        let Some(a) = air.aircraft.get_mut(hit.aircraft) else {
            continue;
        };
        if a.falling() || hit.damage <= 0.0 {
            continue;
        }
        a.health = (a.health - hit.damage).max(0.0);
        if a.health > 0.0 {
            continue;
        }
        let kind = content.aircraft(a.def);
        a.flight = Flight::downed(clock, a.pos, a.heading, kind.speed);
        out.push(PresentationEvent::AircraftDowned {
            at: a.pos,
            aircraft: a.def.0,
            side: a.side,
            by: hit.side,
            weapon: hit.weapon.0,
        });
    }
}
