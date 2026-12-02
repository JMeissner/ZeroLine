//! One beat of a strike: one arm per `Action`.

use crate::abilities::{Effect, EffectKind, Effects, Strike};
use crate::content::{Ability, Action};
use crate::core::clock::Tick;
use crate::core::events::{Blast, BlastArea, EventQueue, Explosion};
use crate::core::rng::Rng;

/// Does `action` of `strike` now: an impact is a blast for `combat::explode`, a reveal an
/// effect that ends `lasts` from now.
pub(super) fn play(
    strike: &Strike,
    ability: &Ability,
    action: Action,
    clock: Tick,
    rng: &mut Rng,
    explosions: &mut EventQueue<Explosion>,
    effects: &mut Effects,
) {
    match action {
        Action::Impact {
            place,
            index,
            of,
            radius,
            damage,
            suppression,
            structure_damage,
        } => explosions.push(Explosion {
            area: BlastArea::Circle {
                at: strike.impact_point(ability, place, index, of, rng),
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
        Action::Reveal { radius, lasts } => {
            effects.effects.insert(Effect {
                side: strike.side,
                kind: EffectKind::Reveal {
                    at: strike.center(ability),
                    radius,
                },
                ends_at: clock + lasts,
            });
        }
    }
}
