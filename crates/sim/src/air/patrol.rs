//! Aircraft on patrol: one whose duty is a patrol fires its weapon while on station and not
//! falling, once each interval.
//!
//! - **Fighters** (plan M21), whose weapon reaches the air, at the nearest enemy aircraft (by
//!   slant range) that isn't falling, whose middle is over the zone and that the weapon
//!   reaches from its altitude. They need no tracking: they have their own radar. The hit
//!   chance is AA's (accuracy at that share of its range × how well it tracks the target's
//!   speed), one draw from the rng per shot. Each shot is an `AirHit` (for `air::apply_hits`)
//!   and an `AirShot`.
//! - **Gunships** (plan M22), whose weapon fires at the ground, at the enemy on the ground in
//!   the zone that their side sees and the weapon can hurt and reach (slant range): of the
//!   kind it prefers first, then the nearest. The shot is a soldier's (`combat::shoot`),
//!   without a line of fire: from above, what its side sees it can hit.
//!
//! Without a target nothing is drawn from the rng.

use crate::air::{Air, Aircraft, Duty, FlyOut, FlyReads};
use crate::combat::{MAX_CHANCE, Shot, ShotOut, shoot};
use crate::content::{AirFire, Cue, Weapon};
use crate::core::events::AirHit;
use crate::core::ids::{AgentId, AircraftId, WeaponDefId};
use crate::core::math::{Scalar, Vec2};
use crate::output::PresentationEvent;

/// The disc an aircraft patrols.
#[derive(Clone, Copy)]
struct Zone {
    center: Vec2,
    radius: Scalar,
}

impl Zone {
    fn holds(&self, p: Vec2) -> bool {
        (p - self.center).length() <= self.radius
    }
}

pub(super) fn fire(air: &mut Air, r: &FlyReads<'_>, w: &mut FlyOut<'_>) {
    let due: Vec<(AircraftId, Zone)> = air
        .aircraft
        .iter()
        .filter_map(|(id, a)| match a.duty {
            Duty::Patrol {
                center,
                radius,
                from,
                until,
                next_shot,
            } if !a.falling() && from <= r.clock && r.clock < until && next_shot <= r.clock => {
                Some((id, Zone { center, radius }))
            }
            Duty::Patrol { .. } | Duty::Carry => None,
        })
        .collect();
    for (id, zone) in due {
        let me = &air.aircraft[id];
        let Some(weapon_id) = r.content.aircraft(me.def).weapon else {
            continue;
        };
        let weapon = r.content.weapon(weapon_id);
        let fired = match weapon.targets.air() {
            Some(fire) => at_aircraft(air, me, zone, (weapon_id, fire), r, w),
            None => at_the_ground(me, zone, (weapon_id, weapon), r, w),
        };
        if fired && let Duty::Patrol { next_shot, .. } = &mut air.aircraft[id].duty {
            *next_shot = r.clock + weapon.interval;
        }
    }
}

/// `me` fires at the nearest enemy aircraft over `zone`, if there is one; whether it did.
fn at_aircraft(
    air: &Air,
    me: &Aircraft,
    zone: Zone,
    (weapon, fire): (WeaponDefId, &AirFire),
    r: &FlyReads<'_>,
    w: &mut FlyOut<'_>,
) -> bool {
    let up = r.content.aircraft(me.def).altitude;
    let mut best: Option<(AircraftId, Scalar)> = None;
    for (other, a) in &air.aircraft {
        if a.side == me.side || a.falling() || !zone.holds(a.pos) {
            continue;
        }
        let ground = (a.pos - me.pos).length();
        let reach = fire.reach_from(up, ground, r.content.aircraft(a.def), Cue::Alone);
        if let Some(slant) = reach
            && best.is_none_or(|(_, b)| slant < b)
        {
            best = Some((other, slant));
        }
    }
    let Some((target, slant)) = best else {
        return false;
    };
    let them = &air.aircraft[target];
    let p = fire
        .chance(slant, r.content.aircraft(them.def), Cue::Alone)
        .clamp(0.0, MAX_CHANCE);
    let hit = w.rng.chance(p);
    w.air_hits.push(AirHit {
        aircraft: target,
        damage: if hit { fire.damage } else { 0.0 },
        side: me.side,
        weapon,
    });
    w.out.push(PresentationEvent::AirShot {
        from: me.pos,
        to: them.pos,
        weapon: weapon.0,
        side: me.side,
        hit,
    });
    true
}

/// `me` fires at the best target on the ground in `zone`, if there is one; whether it did.
fn at_the_ground(
    me: &Aircraft,
    zone: Zone,
    (id, weapon): (WeaponDefId, &Weapon),
    r: &FlyReads<'_>,
    w: &mut FlyOut<'_>,
) -> bool {
    let Some((target, distance)) = on_the_ground(me, zone, weapon, r) else {
        return false;
    };
    let shot = Shot {
        side: me.side,
        weapon: id,
        from: me.pos,
        distance,
        suppression: 0.0,
        moving: false,
    };
    let mut out = ShotOut {
        rng: w.rng,
        hits: w.hits,
        explosions: w.explosions,
        events: w.out,
    };
    shoot(&shot, target, r.forces, r.map, r.content, &mut out);
    true
}

/// The enemy soldier in `zone` that `me`'s `weapon` fires at, and how far he is (slant
/// range, m): seen by its side, of a kind the weapon hurts, in range; of the kind it prefers
/// first, then the nearest, then the first in store order.
fn on_the_ground(
    me: &Aircraft,
    zone: Zone,
    weapon: &Weapon,
    r: &FlyReads<'_>,
) -> Option<(AgentId, Scalar)> {
    let up = r.content.aircraft(me.def).altitude;
    let mut best: Option<(AgentId, (bool, Scalar))> = None;
    for (id, a) in r.forces.agents.iter() {
        if !zone.holds(a.pos) {
            continue;
        }
        let Some(squad) = r.forces.squads.get(a.squad).filter(|s| s.side != me.side) else {
            continue;
        };
        let unit = r.content.unit(squad.unit);
        let slant = ((a.pos - me.pos).length_squared() + up * up).sqrt();
        if !weapon.hurts(unit) || slant > weapon.range || !r.vision.sees(me.side, a.pos) {
            continue;
        }
        let rank = (!weapon.prefers(unit), slant);
        if best.is_none_or(|(_, b)| rank < b) {
            best = Some((id, rank));
        }
    }
    best.map(|(id, (_, slant))| (id, slant))
}
