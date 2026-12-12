//! The state hash of what flies (plan M18): the air rules and aircraft kinds, each weapon's
//! reach into the air, and every aircraft in flight.

use crate::air::stops::Hover;
use crate::air::{Cargo, Duty, Flight};
use crate::content::{AirFire, AirframeDef, Content, Targets};
use crate::core::hash::Fnv1a;
use crate::forces::{Side, Stick};

pub(super) fn hash_targets(h: &mut Fnv1a, targets: Targets) {
    match targets {
        Targets::Ground => h.u8(0),
        Targets::Air(a) => hash_fire(h.u8(1), a),
        Targets::Both(a) => hash_fire(h.u8(2), a),
    };
}

fn hash_fire(h: &mut Fnv1a, a: AirFire) -> &mut Fnv1a {
    h.f32(a.range)
        .f32(a.ceiling)
        .f32(a.tracking)
        .f32(a.accuracy.near)
        .f32(a.accuracy.far)
        .f32(a.damage)
        .f32(a.cued.unwrap_or(0.0))
}

pub(super) fn hash_content(h: &mut Fnv1a, content: &Content) {
    let rules = content.air();
    h.f32(rules.sight)
        .f32(rules.damaged_scatter)
        .u32(rules.fall.0);
    for (_, k) in content.aircraft_kinds() {
        h.bytes(k.id.as_bytes())
            .f32(k.speed)
            .f32(k.altitude)
            .f32(k.health)
            .u8(match k.airframe {
                AirframeDef::Plane => 0,
                AirframeDef::Missile => 1,
                AirframeDef::Helicopter => 2,
            })
            .u32(k.seats);
        match k.crash {
            Some(c) => h.u8(1).f32(c.radius).f32(c.damage).f32(c.suppression),
            None => h.u8(0),
        };
        match k.weapon {
            Some(w) => h.u8(1).u16(w.0),
            None => h.u8(0),
        };
    }
}

/// Every aircraft in flight (its flight's shape included), what each side tracks and the
/// strikes it was warned of.
pub(super) fn hash_state(h: &mut Fnv1a, w: &crate::world::World) {
    use slotmap::Key;
    for (id, a) in w.air.iter() {
        h.u64(id.data().as_ffi())
            .u8(a.side as u8)
            .u16(a.def.0)
            .u64(a.strike.data().as_ffi())
            .u8(a.carrier)
            .f32(a.health)
            .f32(a.pos.x)
            .f32(a.pos.y)
            .f32(a.heading);
        hash_flight(h, &a.flight);
        match a.duty {
            Duty::Carry => h.u8(0),
            Duty::Patrol {
                center,
                radius,
                from,
                until,
                next_shot,
            } => h
                .u8(1)
                .f32(center.x)
                .f32(center.y)
                .f32(radius)
                .u32(from.0)
                .u32(until.0)
                .u32(next_shot.0),
        };
        hash_cargo(h, &a.cargo);
    }
    hash_sticks(h, &w.forces.sticks);
    for side in Side::BOTH {
        let tracked = w.vision.tracked(side);
        h.u32(u32::try_from(tracked.len()).unwrap_or(u32::MAX));
        for id in tracked {
            h.u64(id.data().as_ffi());
        }
        let warned = w.vision.warned(side);
        h.u32(u32::try_from(warned.len()).unwrap_or(u32::MAX));
        for strike in warned {
            h.u64(strike.data().as_ffi());
        }
    }
}

/// Who rides in an aircraft.
fn hash_cargo(h: &mut Fnv1a, cargo: &Cargo) {
    use slotmap::Key;
    match cargo {
        Cargo::Empty => {
            h.u8(0);
        }
        Cargo::Squad { squad, riders } => {
            h.u8(1).u64(squad.data().as_ffi());
            for r in riders {
                h.f32(r.health).f32(r.suppression);
            }
        }
    }
}

/// The paratroopers on their way down.
fn hash_sticks(h: &mut Fnv1a, sticks: &[Stick]) {
    h.u32(u32::try_from(sticks.len()).unwrap_or(u32::MAX));
    for s in sticks {
        h.u8(s.side as u8)
            .u16(s.unit.0)
            .f32(s.at.x)
            .f32(s.at.y)
            .u32(s.lands.0);
        for p in &s.points {
            h.f32(p.x).f32(p.y);
        }
    }
}

/// An aircraft's flight, its shape included.
fn hash_flight(h: &mut Fnv1a, flight: &Flight) {
    match flight {
        Flight::Run {
            path,
            launched,
            at_from,
            speed,
            done,
        } => {
            h.u8(0)
                .u32(launched.0)
                .u32(at_from.0)
                .f32(*speed)
                .u32(done.0);
            for p in path {
                h.f32(p.x).f32(p.y);
            }
        }
        Flight::Orbit {
            home,
            center,
            radius,
            launched,
            arrive,
            leave,
            speed,
        } => {
            h.u8(1)
                .f32(home.x)
                .f32(home.y)
                .f32(center.x)
                .f32(center.y)
                .f32(*radius)
                .u32(launched.0)
                .u32(arrive.0)
                .u32(leave.0)
                .f32(*speed);
        }
        Flight::Dive {
            from,
            to,
            began,
            lands,
        } => {
            h.u8(4)
                .f32(from.x)
                .f32(from.y)
                .f32(to.x)
                .f32(to.y)
                .u32(began.0)
                .u32(lands.0);
        }
        Flight::Missile {
            from,
            to,
            launched,
            arrive,
        } => {
            h.u8(3)
                .f32(from.x)
                .f32(from.y)
                .f32(to.x)
                .f32(to.y)
                .u32(launched.0)
                .u32(arrive.0);
        }
        Flight::Stops {
            home,
            stops,
            launched,
            speed,
        } => {
            h.u8(5).f32(home.x).f32(home.y).u32(launched.0).f32(*speed);
            for s in stops {
                h.f32(s.at.x).f32(s.at.y).u32(s.arrive.0).u32(s.leave.0);
                match s.hover {
                    Hover::Down => h.u8(0),
                    Hover::Facing { round } => h.u8(1).f32(round.x).f32(round.y),
                };
            }
        }
        Flight::Falling {
            since,
            from,
            heading,
            speed,
        } => {
            h.u8(2)
                .u32(since.0)
                .f32(from.x)
                .f32(from.y)
                .f32(*heading)
                .f32(*speed);
        }
    }
}
