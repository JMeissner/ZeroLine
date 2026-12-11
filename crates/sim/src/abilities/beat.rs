//! One beat of a strike: one arm per `Action`.

use crate::abilities::{Delivery, Effect, EffectKind, EffectSource, Effects, Sighting, Strike};
use crate::content::{Ability, Action};
use crate::core::clock::Tick;
use crate::core::events::{Blast, BlastArea, EventQueue, Explosion};

/// Does `action`, the `beat`-th of `strike`, now, delivered `by`: an impact is a blast for
/// `combat::explode` (where `Strike::impact_point_off` says, as the snapshot's `incoming`
/// did; a `largest` one from what `seen` shows), a reveal an effect that ends `lasts` from
/// now (or when its carrier is shot down). A lost carrier's beat does nothing.
#[allow(clippy::too_many_arguments)] // one beat, and where it goes
pub(super) fn play(
    strike: &Strike,
    ability: &Ability,
    action: Action,
    beat: u16,
    by: Delivery,
    seen: &Sighting<'_>,
    clock: Tick,
    explosions: &mut EventQueue<Explosion>,
    effects: &mut Effects,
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
        } => explosions.push(Explosion {
            area: BlastArea::Circle {
                at: strike.impact_point_off(ability, beat, spread, seen),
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
                source,
            });
        }
    }
}
