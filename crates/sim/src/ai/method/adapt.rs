//! A doctrine's traits at work in its pushes (plan M17).
//!
//! - **Learns** (`pick`): when what it lost there turned its pick away from the target it
//!   was on, the radio says so (`Avoiding`): *"North crossing too costly, try elsewhere."*
//! - **Adapts** (`advance`): a gathering whose target now scores `shift` less than the best
//!   other one (reinforced in sight) moves there, once a push (`Shifting`, then `Massing`).
//!   A target taken within `exploit` of the launch: everyone goes straight on through to
//!   the best sector beyond it (`Exploiting`, then `Attacking`), without staging again.
//!
//! Every report stays true. Without the trait, a push goes as `push::advance` has it.

use crate::ai::push::{self, Over, Push, Resolve, Turn};
use crate::ai::scoring::{self, Scores, Weighing};
use crate::ai::view::{CommanderView, OwnSquad};
use crate::ai::{Decision, Report};
use crate::content::DoctrineTuning;
use crate::core::ids::SectorId;
use crate::core::rng::Rng;

/// The best of `scores` (as `scoring::pick`), reporting `Avoiding` when the doctrine learns
/// and its losses at `previous`, the target it was on, are what turned the pick away from it.
pub(super) fn pick(
    tuning: &DoctrineTuning,
    scores: &[Scores],
    previous: Option<SectorId>,
    rng: &mut Rng,
    out: &mut Decision,
) -> Option<SectorId> {
    let picked = scoring::pick(scores, tuning.target.tie, rng)?;
    if tuning.traits.learns.is_some()
        && let Some(prev) = previous
        && prev != picked
        && let (Some(p), Some(b)) = (
            scores.iter().find(|s| s.sector == prev),
            scores.iter().find(|s| s.sector == picked),
        )
        && p.total + tuning.target.weights.fresh * (1.0 - p.fresh) >= b.total
    {
        out.reports.push(Report::Avoiding { sector: prev });
    }
    Some(picked)
}

/// A push's turn with the doctrine's `adapts` trait: a shift of its gathering, or the push
/// on through a sector that fell fast. `taken`: the other efforts' targets.
pub(super) fn advance(
    tuning: &DoctrineTuning,
    weighing: Weighing<'_>,
    p: Push,
    view: &CommanderView<'_>,
    squads: &[OwnSquad],
    taken: &[SectorId],
    out: &mut Decision,
) -> Turn {
    let Some(adapts) = tuning.traits.adapts else {
        return push::advance(p, tuning, view, squads, out);
    };
    if let Push::Gathering {
        target,
        resolve: Resolve::Firm,
        ..
    } = p
        && let Some(to) = shift_to(weighing, view, squads, target, taken, adapts.shift)
        && let Some(staging) = scoring::staging_place(view, to)
    {
        out.reports.push(Report::Shifting { from: target, to });
        let shifted = match push::gather_on(view, squads, to, staging, out) {
            Push::Gathering {
                target,
                staging,
                since,
                armor,
                ..
            } => Push::Gathering {
                target,
                staging,
                since,
                armor,
                resolve: Resolve::Shifted,
            },
            other => other,
        };
        return Turn::Goes(shifted);
    }
    let turn = push::advance(p, tuning, view, squads, out);
    if let (Push::Attacking { target, since, .. }, Turn::Over(Over::Taken)) = (p, turn)
        && view.clock().0.saturating_sub(since.0) <= adapts.exploit.0
        && let Some(next) = beyond(weighing, view, squads, target, taken)
    {
        out.ends.push(Over::Taken);
        if let Some(staging) = scoring::staging_place(view, next) {
            out.reports.push(Report::Exploiting { sector: next });
            let gathering = Push::Gathering {
                target: next,
                staging,
                since: view.clock(),
                armor: false,
                resolve: Resolve::Firm,
            };
            let everyone: Vec<&OwnSquad> = squads.iter().collect();
            if let Turn::Goes(going @ Push::Attacking { .. }) =
                push::go(gathering, tuning, view, squads, &everyone, out)
            {
                return Turn::Goes(going);
            }
        }
        // Nothing to go on through to: as if it had been taken.
        out.ends.pop();
    }
    turn
}

/// The candidate a gathering on `target` should shift to: the best other (not `taken`)
/// scoring at least `shift` above it, with persistence left out.
fn shift_to(
    weighing: Weighing<'_>,
    view: &CommanderView<'_>,
    squads: &[OwnSquad],
    target: SectorId,
    taken: &[SectorId],
    shift: crate::core::math::Scalar,
) -> Option<SectorId> {
    let scores = scoring::score_around(view, weighing, None, squads);
    let own = scores.iter().find(|s| s.sector == target)?.total;
    scores
        .iter()
        .filter(|s| s.sector != target && !taken.contains(&s.sector))
        .filter(|s| s.total - own >= shift)
        .max_by(|a, b| a.total.total_cmp(&b.total).then(b.sector.cmp(&a.sector)))
        .map(|s| s.sector)
}

/// The best candidate bordering `taken_now` (just taken), but the other efforts' targets.
fn beyond(
    weighing: Weighing<'_>,
    view: &CommanderView<'_>,
    squads: &[OwnSquad],
    taken_now: SectorId,
    taken: &[SectorId],
) -> Option<SectorId> {
    let scores = scoring::score_around(view, weighing, None, squads);
    scores
        .iter()
        .filter(|s| !taken.contains(&s.sector))
        .filter(|s| {
            view.borders().iter().any(|b| {
                (b.a == taken_now && b.b == s.sector) || (b.b == taken_now && b.a == s.sector)
            })
        })
        .max_by(|a, b| a.total.total_cmp(&b.total).then(b.sector.cmp(&a.sector)))
        .map(|s| s.sector)
}

#[cfg(test)]
mod tests;
