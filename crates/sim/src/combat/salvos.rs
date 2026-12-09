//! Weapons that fire in salvos (a rocket truck's, `salvo`): a gunner fires its `rounds` at
//! his weapon's interval, then reloads for `reload` before the next salvo, whatever he aims
//! at, moving or not. Each gunner's launcher is a fact (`Combat`'s `launchers`): the rounds
//! fired of this salvo, or the tick its reload ends. Written only from `fire`.

use slotmap::SecondaryMap;

use crate::content::Salvo;
use crate::core::clock::Tick;
use crate::core::ids::AgentId;
use crate::core::math::Scalar;

/// Where a gunner's salvo stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Launcher {
    /// `fired` rounds of this salvo are gone.
    Firing { fired: u32 },
    /// Empty since `since`: the next salvo can start at `until`.
    Reloading { since: Tick, until: Tick },
}

/// When `id`'s reload started and ends, if he's reloading at `clock`.
pub(super) fn reloading(
    launchers: &SecondaryMap<AgentId, Launcher>,
    id: AgentId,
    clock: Tick,
) -> Option<(Tick, Tick)> {
    match launchers.get(id) {
        Some(&Launcher::Reloading { since, until }) if clock < until => Some((since, until)),
        _ => None,
    }
}

/// Counts a round `id` just fired at `clock`, and says when he fires next: `next`, his
/// weapon's usual gap, until the salvo's last round; after it, `reload` (stretched like the
/// gap, by `jitter`).
pub(super) fn fired(
    launchers: &mut SecondaryMap<AgentId, Launcher>,
    id: AgentId,
    salvo: Salvo,
    clock: Tick,
    next: Tick,
    jitter: Scalar,
) -> Tick {
    let fired = match launchers.get(id) {
        Some(&Launcher::Firing { fired }) => fired + 1,
        _ => 1,
    };
    if fired < salvo.rounds {
        launchers.insert(id, Launcher::Firing { fired });
        return next;
    }
    #[allow(clippy::cast_precision_loss)] // reloads are a few thousand ticks at most
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let reload = ((salvo.reload.0 as Scalar * jitter + 0.5) as u32).max(1);
    let until = Tick(clock.0 + reload);
    launchers.insert(
        id,
        Launcher::Reloading {
            since: clock,
            until,
        },
    );
    until
}
