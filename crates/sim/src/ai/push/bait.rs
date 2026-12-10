//! The *Cooldown hunter*'s bait (plan M17): when a push is due to launch, a showy share of
//! its squads goes in first (`Probing`: a small group at the target), the vehicles and
//! assault squads before line infantry. The rest wait in the zone until a strike of the
//! enemy's lands on the commander's soldiers (it knows only what it suffered; cooldowns are
//! public), then launch while the guns reload; or after `wait`. The tell: a gathering that's
//! too loud and too obvious. The counter: hold your abilities, and meet the bait with units.

use crate::ai::push::{Push, assault, support};
use crate::ai::scoring;
use crate::ai::view::{CommanderView, OwnSquad};
use crate::ai::{Decision, Report};
use crate::content::Bait;
use crate::core::clock::Tick;
use crate::core::ids::SectorId;
use crate::core::math::{Scalar, Vec2};

/// Sends the bait from the squads `here`: `share` of them (at least one, and at least one
/// left behind), those that can go in, vehicles and short reach first. `None` when there
/// are too few to split.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
#[allow(clippy::cast_sign_loss)] // a share of a small count
pub fn send(
    bait: Bait,
    view: &CommanderView<'_>,
    here: &[&OwnSquad],
    target: SectorId,
    staging: Vec2,
    armor: bool,
    out: &mut Decision,
) -> Option<Push> {
    let mut can: Vec<&OwnSquad> = here
        .iter()
        .copied()
        .filter(|s| !support::supports(view, s))
        .filter(|s| scoring::reaches(view, view.unit(s.unit).movement, target))
        .collect();
    if can.len() < 2 {
        return None;
    }
    // The showiest first: what can't hold a house (vehicles), then the shortest reach.
    can.sort_by(|a, b| {
        let (ua, ub) = (view.unit(a.unit), view.unit(b.unit));
        ua.garrison
            .cmp(&ub.garrison)
            .then(
                view.weapon_range(a.unit)
                    .total_cmp(&view.weapon_range(b.unit)),
            )
            .then(a.squad.index.cmp(&b.squad.index))
    });
    let count = ((bait.share * here.len() as Scalar).round() as usize).clamp(1, can.len() - 1);
    let goal = view.rally_point(target);
    for s in &can[..count] {
        out.commands.push(assault(s.squad, goal));
    }
    out.reports.push(Report::Probing { sector: target });
    Some(Push::Baiting {
        target,
        staging,
        sent: view.clock(),
        armor,
    })
}

/// Whether a strike of the enemy's cast since `sent` is landing on its soldiers now.
pub fn drawn(view: &CommanderView<'_>, sent: Tick) -> bool {
    view.strikes_on_me().iter().any(|s| s.cast.0 >= sent.0)
}

#[cfg(test)]
mod tests;
