//! Fighters on patrol (plan M21): an aircraft whose duty is a patrol fires its weapon, while
//! on station and not falling, at the nearest enemy aircraft (by slant range) that isn't
//! falling, whose middle is over its zone and that its weapon reaches from its altitude. It
//! needs no tracking: fighters have their own radar. The hit chance is AA's (accuracy at that
//! share of its range × how well it tracks the target's speed), one draw from the rng per
//! shot, none without a target. Each shot is an `AirHit` (for `air::apply_hits`) and an
//! `AirShot`; the next comes the weapon's interval later.

use crate::air::{Air, Duty};
use crate::combat::MAX_CHANCE;
use crate::content::{Content, Cue};
use crate::core::clock::Tick;
use crate::core::events::{AirHit, EventQueue};
use crate::core::ids::AircraftId;
use crate::core::math::Scalar;
use crate::core::rng::Rng;
use crate::output::PresentationEvent;

pub(super) fn fire(
    air: &mut Air,
    content: &Content,
    clock: Tick,
    rng: &mut Rng,
    hits: &mut EventQueue<AirHit>,
    out: &mut EventQueue<PresentationEvent>,
) {
    let due: Vec<AircraftId> = air
        .aircraft
        .iter()
        .filter(|(_, a)| match a.duty {
            Duty::Patrol {
                from,
                until,
                next_shot,
                ..
            } => !a.falling() && from <= clock && clock < until && next_shot <= clock,
            Duty::Carry => false,
        })
        .map(|(id, _)| id)
        .collect();
    for id in due {
        let me = &air.aircraft[id];
        let kind = content.aircraft(me.def);
        let Some(weapon_id) = kind.weapon else {
            continue;
        };
        let weapon = content.weapon(weapon_id);
        let Some(fire) = weapon.targets.air() else {
            continue;
        };
        let Duty::Patrol { center, radius, .. } = me.duty else {
            continue;
        };
        let mut best: Option<(AircraftId, Scalar)> = None;
        for (other, a) in &air.aircraft {
            if a.side == me.side || a.falling() || (a.pos - center).length() > radius {
                continue;
            }
            let ground = (a.pos - me.pos).length();
            let reach = fire.reach_from(kind.altitude, ground, content.aircraft(a.def), Cue::Alone);
            if let Some(slant) = reach
                && best.is_none_or(|(_, b)| slant < b)
            {
                best = Some((other, slant));
            }
        }
        let Some((target, slant)) = best else {
            continue;
        };
        let at = air.aircraft[target].pos;
        let p = fire
            .chance(
                slant,
                content.aircraft(air.aircraft[target].def),
                Cue::Alone,
            )
            .clamp(0.0, MAX_CHANCE);
        let hit = rng.chance(p);
        let side = me.side;
        let from = me.pos;
        hits.push(AirHit {
            aircraft: target,
            damage: if hit { fire.damage } else { 0.0 },
            side,
            weapon: weapon_id,
        });
        out.push(PresentationEvent::AirShot {
            from,
            to: at,
            weapon: weapon_id.0,
            side,
            hit,
        });
        if let Duty::Patrol { next_shot, .. } = &mut air.aircraft[id].duty {
            *next_shot = clock + weapon.interval;
        }
    }
}
