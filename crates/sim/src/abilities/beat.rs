//! One beat of a strike: one arm per `Action`.

use crate::abilities::{
    Delivery, Effect, EffectKind, EffectSource, Effects, RunOut, Sighting, Strike,
};
use crate::air::Air;
use crate::content::{Ability, Action, Quarry};
use crate::core::clock::Tick;
use crate::core::events::{Blast, BlastArea, Explosion, Handling, Landing};

/// Does `action`, the next of `strike`, now, delivered `by`: an impact is a blast for
/// `combat::explode` (where `Strike::impact_point_off` says, as the snapshot's `incoming`
/// did; a `largest` one from what `seen` shows), a reveal an effect that ends `lasts` from
/// now (or when its carrier is shot down; a sweep for vehicles only), a set-down an order to
/// the helicopter, a drop a jump from where the plane is in `air`. A lost carrier's beat does
/// nothing, and so does a patrol's.
#[allow(clippy::too_many_arguments)] // one beat, and where it goes
pub(super) fn play(
    strike: &Strike,
    ability: &Ability,
    action: Action,
    by: Delivery,
    air: &Air,
    seen: &Sighting<'_>,
    clock: Tick,
    effects: &mut Effects,
    w: &mut RunOut<'_>,
) {
    let (spread, source) = match by {
        Delivery::Lost => return,
        Delivery::Overhead => (0.0, EffectSource::Overhead),
        Delivery::Carried { by, spread } => (spread, EffectSource::Carried(by)),
    };
    match action {
        Action::Impact {
            radius,
            damage,
            suppression,
            structure_damage,
            ..
        } => w.explosions.push(Explosion {
            area: BlastArea::Circle {
                at: strike.impact_point_off(ability, strike.next, spread, seen),
                radius,
            },
            damage,
            suppression,
            structure_damage,
            from: Blast::Ability {
                ability: strike.ability.0,
                side: strike.side,
            },
        }),
        Action::Reveal {
            radius,
            lasts,
            only,
        } => {
            let at = strike.center(ability);
            effects.effects.insert(Effect {
                side: strike.side,
                kind: match only {
                    Quarry::Any => EffectKind::Reveal { at, radius },
                    Quarry::Vehicles => EffectKind::Sweep { at, radius },
                },
                ends_at: clock + lasts,
                source,
            });
        }
        Action::SetDown { .. } => {
            if let EffectSource::Carried(aircraft) = source {
                w.handling.push(Handling::SetDown {
                    aircraft,
                    at: strike.center(ability),
                });
            }
        }
        Action::Drop { unit, falls } => {
            let at = strike.center(ability);
            let from = match source {
                EffectSource::Carried(id) => air.get(id).map_or(at, |a| a.pos),
                EffectSource::Overhead => at,
            };
            w.landings.push(Landing::Jump {
                side: strike.side,
                unit,
                from,
                at,
                radius: ability.reach(),
                falls,
            });
        }
        // A patrol's work is its aircraft's (`air::fly`); a loiter and a pickup are the
        // runner's.
        Action::Patrol { .. } | Action::Loiter { .. } | Action::Pickup { .. } => {}
    }
}
