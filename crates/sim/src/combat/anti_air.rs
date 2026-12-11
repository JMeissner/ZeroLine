//! Firing at aircraft (plan M18). A soldier whose weapon reaches the air fires at the
//! nearest enemy aircraft his side tracks that it reaches (no higher than its ceiling, within
//! its slant range, inside an emplaced gun's traverse), before anything on the ground; one
//! already aimed at an aircraft keeps it while it's valid. Each shot is an `AirHit` (0 damage
//! on a miss), a `Fired` (AA shows where it is) and an `AirShot`. Its hit chance is the
//! weapon's air accuracy at that slant range, × how well it tracks the aircraft's speed, less
//! for the shooter's suppression and for firing on the move. Without an aircraft in reach it
//! draws nothing from the rng.

use crate::air::Aircraft;
use crate::combat::Aim;
use crate::combat::fire::{Field, Out, next_shot};
use crate::combat::hit_chance::MAX_CHANCE;
use crate::content::{AirFire, Unit, Weapon};
use crate::core::events::{AirHit, Fired};
use crate::core::ids::{AgentId, AircraftId, WeaponDefId};
use crate::core::math::Scalar;
use crate::forces::{Agent, Side};
use crate::output::PresentationEvent;

/// What a soldier who may fire does about aircraft: his next aim if he has one in reach
/// (still aiming, firing, or a new one), none if nothing in the air is.
#[allow(clippy::too_many_arguments)] // one soldier and his weapon, spelled out
pub(super) fn soldier(
    f: &Field<'_>,
    out: &mut Out<'_>,
    id: AgentId,
    me: &Agent,
    side: Side,
    unit: &Unit,
    weapon: (WeaponDefId, &Weapon),
    fire: &AirFire,
    aim: Aim,
) -> Option<Aim> {
    if f.vision.tracked(side).is_empty() {
        return None;
    }
    let held = match aim {
        Aim::Tracking {
            aircraft,
            next_shot,
        } => reach(f, me, side, unit, fire, aircraft).map(|slant| (aircraft, slant, next_shot)),
        Aim::Searching { .. } | Aim::Engaging { .. } => None,
    };
    let Some((aircraft, slant, due)) = held else {
        let (aircraft, _) = nearest(f, me, side, unit, fire)?;
        return Some(Aim::Tracking {
            aircraft,
            next_shot: f.clock + weapon.1.aim,
        });
    };
    if f.clock < due {
        return Some(Aim::Tracking {
            aircraft,
            next_shot: due,
        });
    }
    let target = f.air.get(aircraft).expect("in reach");
    let kind = f.content.aircraft(target.def);
    let rules = f.content.combat();
    let rattled = 1.0 - rules.suppression.accuracy * me.suppression;
    let moving = if me.moving() {
        rules.moving_accuracy
    } else {
        1.0
    };
    let p = (fire.chance(slant, kind) * rattled * moving).clamp(0.0, MAX_CHANCE);
    let hit = out.rng.chance(p);
    out.air_hits.push(AirHit {
        aircraft,
        damage: if hit { fire.damage } else { 0.0 },
        side,
        weapon: weapon.0,
    });
    out.fired.push(Fired { side, at: me.pos });
    out.events.push(PresentationEvent::AirShot {
        from: me.pos,
        to: target.pos,
        weapon: weapon.0.0,
        side,
        hit,
    });
    Some(Aim::Tracking {
        aircraft,
        next_shot: next_shot(f, out, id, me, weapon.1),
    })
}

/// The slant range to `aircraft` if `me` may fire at it: an enemy his side tracks, not
/// falling, that his weapon reaches, inside his traverse.
fn reach(
    f: &Field<'_>,
    me: &Agent,
    side: Side,
    unit: &Unit,
    fire: &AirFire,
    aircraft: AircraftId,
) -> Option<Scalar> {
    let a = f.air.get(aircraft)?;
    if a.side == side || a.falling() || !f.vision.tracked(side).contains(&aircraft) {
        return None;
    }
    in_reach(f, me, unit, fire, a)
}

fn in_reach(
    f: &Field<'_>,
    me: &Agent,
    unit: &Unit,
    fire: &AirFire,
    a: &Aircraft,
) -> Option<Scalar> {
    let toward = a.pos - me.pos;
    if !unit.mobility.bears(me.heading, toward) {
        return None;
    }
    fire.reach(toward.length(), f.content.aircraft(a.def))
}

/// The nearest aircraft (by slant range) `me` may fire at; ties go to the first tracked.
fn nearest(
    f: &Field<'_>,
    me: &Agent,
    side: Side,
    unit: &Unit,
    fire: &AirFire,
) -> Option<(AircraftId, Scalar)> {
    let mut best: Option<(AircraftId, Scalar)> = None;
    for &id in f.vision.tracked(side) {
        let Some(slant) = reach(f, me, side, unit, fire, id) else {
            continue;
        };
        if best.is_none_or(|(_, b)| slant < b) {
            best = Some((id, slant));
        }
    }
    best
}
