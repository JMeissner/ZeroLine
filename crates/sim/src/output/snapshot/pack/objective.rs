//! The objective's header words, and each destructible's state word (with the viewer's
//! wiring of a bridge).

use crate::map::{DestructibleState, Map};
use crate::mission::Phase;
use crate::objectives::Outcome;
use crate::output::snapshot::pack::{Held, Sources, word};
use crate::output::snapshot::{NO_CLOCK, NO_SIDE, View};

/// How the battle ended: outcome bits 0–7 (0 none, 1 won, 2 lost), reason 8–15, the lost
/// sector 16–31.
pub(super) fn objective_word(phase: Phase) -> u32 {
    match phase {
        Phase::Resolved {
            outcome: Outcome::Won { reason },
            ..
        } => 1 | (reason.code() << 8),
        Phase::Resolved {
            outcome: Outcome::Lost { reason },
            ..
        } => {
            let sector = match reason {
                crate::objectives::LossReason::SectorLost { sector } => u32::from(sector.0),
                _ => 0,
            };
            2 | (reason.code() << 8) | (sector << 16)
        }
        Phase::Prep | Phase::Assault { .. } => 0,
    }
}

/// Ticks left on the objective's clock, in the assault (`NO_CLOCK` otherwise).
pub(super) fn ticks_left(src: &Sources<'_>) -> u32 {
    match (&src.mission.objective, src.phase) {
        (Some(o), Phase::Assault { since }) => o.seconds.0.saturating_sub(src.clock.since(since).0),
        _ => NO_CLOCK,
    }
}

/// Each destructible's state word. An enemy garrison counts only its visible occupants,
/// and shows its side only if one is seen. A bridge carries the viewer's wiring.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // 0–127
pub(super) fn buildings(src: &Sources<'_>, view: View, held: &[Held], bytes: &mut Vec<u8>) {
    let map: &Map = src.map;
    let rules = src.content.combat().wire;
    for (i, (d, h)) in map.destructibles().iter().zip(held).enumerate() {
        let destroyed = u32::from(d.state == DestructibleState::Destroyed);
        let wiring = match view {
            View::Side { side } if destroyed == 0 => {
                let id = crate::core::ids::DestructibleId(u16::try_from(i).expect("u16 ids"));
                (src.charges.progress(side, id, &rules) * 127.0) as u32
            }
            View::Side { .. } | View::All => 0,
        };
        let (side, count) = match (view, h.side) {
            (_, None) => (None, 0),
            (View::All, Some(side)) => (Some(side), h.all),
            (View::Side { side: me }, Some(side)) if side == me => (Some(side), h.all),
            (View::Side { .. }, Some(side)) => ((h.visible > 0).then_some(side), h.visible),
        };
        let side = side.map_or(NO_SIDE, |s| u32::from(s as u8));
        word(
            bytes,
            destroyed | (wiring.min(127) << 1) | (side << 8) | (count.min(0xffff) << 16),
        );
    }
}
