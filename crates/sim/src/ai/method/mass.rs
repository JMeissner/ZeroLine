//! Massed pushes (*Steamroller*, plan M8, Decision 7): on one axis at a time or, with
//! `axes`, on several at once (M13: a large map's front is too wide for one).
//!
//! Each axis is one effort (`ai::effort`): **Waiting** until it has squads; then it scores
//! the candidates and pushes on the best (`ai::push`: gathering, reported as `Massing`,
//! then the launch), and when the push is over (taken: the next gathering stages from the
//! taken ground; spent; cut) it gathers again on a re-scored target. New waves join the
//! gathering, or the reserve.
//!
//! With several axes, each push has its own target (never another push's) and its share of
//! the squads, re-dealt every decision (`shares`): a squad assaulting a push's target stays
//! in it; the others go to the nearest staging point, each push taking at most an even
//! share. With one axis every squad is the push's.
//!
//! Reports are always true: every `Massing` is followed by `Attacking` on the same sector, no
//! sooner than `staging.min`, or by a new `Massing` when the target is cut.

use crate::ai::Decision;
use crate::ai::effort::Effort;
use crate::ai::escort;
use crate::ai::method::Ending;
use crate::ai::push::{self, Turn, zones};
use crate::ai::scoring::{self, Scores, Weighing};
use crate::ai::view::{CommanderView, OwnSquad};
use crate::content::DoctrineTuning;
use crate::core::ids::SectorId;
use crate::core::math::{Scalar, Vec2};
use crate::core::rng::Rng;
use crate::forces::SquadOrder;

/// What the method reads: the doctrine and what the commander remembers.
#[derive(Clone, Copy)]
pub struct Mass<'a> {
    pub tuning: &'a DoctrineTuning,
    pub weighing: Weighing<'a>,
    pub ending: Ending,
}

impl Mass<'_> {
    /// The scores of every candidate as the next decision of the first axis would weigh
    /// them (the memory already updated).
    pub fn explain(self, efforts: &[Effort], view: &CommanderView<'_>) -> Vec<Scores> {
        let current = efforts
            .first()
            .and_then(Effort::push)
            .map(push::Push::target);
        scoring::score(view, self.weighing, current)
    }

    /// One decision: every axis moves on, the squads get their standing orders, and at most
    /// one bombardment.
    pub fn decide(
        self,
        efforts: &mut [Effort],
        view: &CommanderView<'_>,
        rng: &mut Rng,
        out: &mut Decision,
    ) {
        let all: Vec<OwnSquad> = escort::line(self.tuning, view);
        for i in 0..efforts.len() {
            let share: Vec<OwnSquad> = shares(efforts, view, &all)[i].iter().map(|s| **s).collect();
            efforts[i] = self.next(efforts, i, view, &share, &all, rng, out);
        }
        // The standing orders go to the squads as the new pushes share them.
        let shares = shares(efforts, view, &all);
        for (effort, share) in efforts.iter().zip(&shares) {
            if let Some(p) = effort.push() {
                let (at, everyone) = p.standing();
                let size = self.tuning.timing.staging_size;
                zones::standing_orders(at, everyone, share, size, view, out);
            }
        }
        let stagings: Vec<Vec2> = efforts
            .iter()
            .filter_map(Effort::push)
            .map(push::Push::staging)
            .collect();
        if !stagings.is_empty() {
            zones::erase_unheld(&stagings, view, out);
        }
        let targets: Vec<SectorId> = efforts
            .iter()
            .filter_map(Effort::push)
            .map(push::Push::target)
            .collect();
        super::call_in(self.tuning, self.weighing, &targets, view, out);
    }

    /// Every transition of axis `i`, in one place: the next state, the commands of the
    /// transition and its reports. `squads` is its share; `all`, every squad that isn't
    /// shaken.
    #[allow(clippy::too_many_arguments)]
    fn next(
        self,
        efforts: &[Effort],
        i: usize,
        view: &CommanderView<'_>,
        squads: &[OwnSquad],
        all: &[OwnSquad],
        rng: &mut Rng,
        out: &mut Decision,
    ) -> Effort {
        let taken = taken(efforts, i);
        let active = efforts.iter().filter(|e| e.push().is_some()).count();
        match &efforts[i] {
            // A push starts when there are squads to share with the others.
            Effort::Waiting if self.ending == Ending::Continue && all.len() > active => {
                self.gather(view, all, None, &taken, rng, out)
            }
            // (A mass never probes, fixes or thrusts.)
            Effort::Waiting
            | Effort::Probing { .. }
            | Effort::Fixing { .. }
            | Effort::Thrusting { .. }
            | Effort::Decoy { .. }
            | Effort::Assembling { .. }
            | Effort::Sieging { .. }
            | Effort::Infiltrating { .. } => efforts[i].clone(),
            Effort::Pushing(p) => match super::adapt::advance(
                self.tuning,
                self.weighing,
                *p,
                view,
                squads,
                &taken,
                out,
            ) {
                Turn::Goes(p) => Effort::Pushing(p),
                // Taken: on to the next, staging from the taken ground. Spent, cut, or
                // nobody left: gather again, wherever is best now.
                Turn::Over(over) => {
                    out.ends.push(over);
                    match self.ending {
                        Ending::Continue => {
                            self.gather(view, squads, over.current(), &taken, rng, out)
                        }
                        Ending::WindDown => Effort::Waiting,
                    }
                }
            },
        }
    }

    /// Scores the candidates (but those in `taken`, the other axes' targets) and starts
    /// gathering on the best (reporting `Massing`), or waits when there's nobody to push
    /// with or nothing to attack.
    fn gather(
        self,
        view: &CommanderView<'_>,
        squads: &[OwnSquad],
        current: Option<SectorId>,
        taken: &[SectorId],
        rng: &mut Rng,
        out: &mut Decision,
    ) -> Effort {
        if squads.is_empty() {
            return Effort::Waiting;
        }
        let mut scores = scoring::score(view, self.weighing, current);
        scores.retain(|s| !taken.contains(&s.sector));
        let Some(sector) = super::adapt::pick(self.tuning, &scores, current, rng, out) else {
            return Effort::Waiting;
        };
        let Some(staging) = scoring::staging_place(view, sector) else {
            return Effort::Waiting;
        };
        Effort::Pushing(push::gather_on(view, squads, sector, staging, out))
    }
}

/// Each axis's squads: a squad assaulting an axis's target is that axis's; the others go
/// to the axis with the nearest staging point that still has room (an even share of all,
/// rounded up), nearest pairs first. A waiting axis has none.
fn shares<'s>(
    efforts: &[Effort],
    view: &CommanderView<'_>,
    squads: &'s [OwnSquad],
) -> Vec<Vec<&'s OwnSquad>> {
    let pushes: Vec<Option<push::Push>> = efforts.iter().map(Effort::push).collect();
    let mut shares: Vec<Vec<&OwnSquad>> = vec![Vec::new(); pushes.len()];
    let active = pushes.iter().filter(|p| p.is_some()).count();
    if active == 0 {
        return shares;
    }
    let room = squads.len().div_ceil(active);
    let mut free: Vec<&OwnSquad> = Vec::new();
    for s in squads {
        let into = pushes.iter().position(|p| match (p, s.order) {
            (Some(push::Push::Attacking { target, .. }), SquadOrder::Assault { to }) => {
                to == view.rally_point(*target)
            }
            _ => false,
        });
        match into {
            Some(i) => shares[i].push(s),
            None => free.push(s),
        }
    }
    let mut pairs: Vec<(Scalar, usize, usize)> = Vec::new();
    for (k, s) in free.iter().enumerate() {
        for (i, p) in pushes.iter().enumerate() {
            if let Some(p) = p {
                pairs.push(((s.centroid - p.staging()).length_squared(), k, i));
            }
        }
    }
    // Nearest first; ties: the earlier squad, then the earlier push.
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut dealt = vec![false; free.len()];
    for (_, k, i) in pairs {
        if !dealt[k] && shares[i].len() < room {
            shares[i].push(free[k]);
            dealt[k] = true;
        }
    }
    // Whoever is left (every push full) joins the nearest.
    for (k, s) in free.iter().enumerate().filter(|(k, _)| !dealt[*k]) {
        let nearest = pushes
            .iter()
            .enumerate()
            .filter_map(|(i, p)| p.map(|p| (i, (s.centroid - p.staging()).length_squared())))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i);
        if let Some(i) = nearest {
            shares[i].push(free[k]);
        }
    }
    // In the order they're listed, so commands keep the view's order.
    for share in &mut shares {
        share.sort_by_key(|s| squads.iter().position(|q| q.squad == s.squad));
    }
    shares
}

/// The other axes' targets.
fn taken(efforts: &[Effort], i: usize) -> Vec<SectorId> {
    efforts
        .iter()
        .enumerate()
        .filter(|(j, _)| *j != i)
        .flat_map(|(_, e)| e.targets())
        .collect()
}

#[cfg(test)]
mod tests;
