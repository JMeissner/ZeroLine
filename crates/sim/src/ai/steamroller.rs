//! *Steamroller*: massed pushes (plan M8, Decision 7), on one axis at a time or, with the
//! plan's `axes`, on several at once (M13: a large map's front is too wide for one).
//!
//! Each push is one `Push` (`ai::push`): **Waiting** until it has squads; then it scores the
//! candidates and gathers on the best (reported as `Massing`), launches, and when the push is
//! over (taken: the next gathering stages from the taken ground; spent; cut) it gathers
//! again on a re-scored target. New waves join the gathering, or the reserve.
//!
//! With several axes, each push has its own target (never another push's) and its share of
//! the squads, re-dealt every decision (`shares`): a squad assaulting a push's target stays
//! in it; the others go to the nearest staging point, each push taking at most an even
//! share. With one axis every squad is the push's, as before.
//!
//! Reports are always true: every `Massing` is followed by `Attacking` on the same sector, no
//! sooner than `staging.min`, or by a new `Massing` when the target is cut.
//!
//! While a push gathers or goes in, it **bombards** what it sees in the target (`bombard`,
//! plan M9, Decision 10): the pre-bombardment, and fire on the defenders the push meets.

use crate::ai::picture::Picture;
use crate::ai::push::{self, Push, Turn, bombard, zones};
use crate::ai::scoring::{self, Scores};
use crate::ai::view::{CommanderView, OwnSquad};
use crate::ai::{Decision, Doctrine, Intel};
use crate::content::DoctrineTuning;
use crate::core::clock::Duration;
use crate::core::ids::SectorId;
use crate::core::math::{Scalar, Vec2};
use crate::core::rng::Rng;
use crate::forces::SquadOrder;

#[derive(Clone, Debug, PartialEq)]
pub struct Steamroller {
    tuning: DoctrineTuning,
    /// One per axis, in order.
    pushes: Vec<Push>,
    picture: Picture,
}

impl Steamroller {
    /// `axes` pushes at once (at least one).
    pub fn new(tuning: DoctrineTuning, axes: usize, sectors: usize) -> Steamroller {
        let axes = axes.max(1);
        Steamroller {
            tuning,
            pushes: vec![Push::Waiting; axes],
            picture: Picture::new(sectors),
        }
    }

    pub fn period(&self) -> Duration {
        self.tuning.period
    }

    /// The first push.
    pub fn push(&self) -> Push {
        self.pushes[0]
    }

    pub fn pushes(&self) -> &[Push] {
        &self.pushes
    }

    pub fn picture(&self) -> &Picture {
        &self.picture
    }

    /// The scores of every candidate as the next decision of the first push would weigh
    /// them.
    pub fn explain(&self, view: &CommanderView<'_>) -> Vec<Scores> {
        let mut picture = self.picture.clone();
        picture.update(view);
        scoring::score(
            view,
            &picture,
            self.tuning.memory,
            self.pushes[0].target(),
            &self.tuning.weights,
        )
    }

    /// Each push's squads: a squad assaulting a push's target is that push's; the others go
    /// to the push with the nearest staging point that still has room (an even share of
    /// all, rounded up), nearest pairs first. A waiting push has none.
    fn shares<'s>(
        &self,
        view: &CommanderView<'_>,
        squads: &'s [OwnSquad],
    ) -> Vec<Vec<&'s OwnSquad>> {
        let mut shares: Vec<Vec<&OwnSquad>> = vec![Vec::new(); self.pushes.len()];
        let active = self.pushes.iter().filter(|p| p.staging().is_some()).count();
        if active == 0 {
            return shares;
        }
        let room = squads.len().div_ceil(active);
        let mut free: Vec<&OwnSquad> = Vec::new();
        for s in squads {
            let into = self.pushes.iter().position(|p| match (p, s.order) {
                (Push::Attacking { target, .. }, SquadOrder::Assault { to }) => {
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
            for (i, p) in self.pushes.iter().enumerate() {
                if let Some(at) = p.staging() {
                    pairs.push(((s.centroid - at).length_squared(), k, i));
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
            let nearest = self
                .pushes
                .iter()
                .enumerate()
                .filter_map(|(i, p)| {
                    p.staging()
                        .map(|at| (i, (s.centroid - at).length_squared()))
                })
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

    /// The other pushes' targets.
    fn taken(&self, i: usize) -> Vec<SectorId> {
        self.pushes
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .filter_map(|(_, p)| p.target())
            .collect()
    }

    /// Every transition of push `i`, in one place: the next state, the commands of the
    /// transition and its reports. `squads` is its share; `all`, every squad that isn't
    /// shaken.
    fn next_push(
        &self,
        i: usize,
        view: &CommanderView<'_>,
        squads: &[OwnSquad],
        all: &[OwnSquad],
        rng: &mut Rng,
        out: &mut Decision,
    ) -> Push {
        let taken = self.taken(i);
        let active = self.pushes.iter().filter(|p| p.staging().is_some()).count();
        match self.pushes[i] {
            // A push starts when there are squads to share with the others.
            Push::Waiting if all.len() > active => self.gather(view, all, None, &taken, rng, out),
            Push::Waiting => Push::Waiting,
            p => match push::advance(p, &self.tuning, view, squads, out) {
                Turn::Goes(p) => p,
                // Taken: on to the next, staging from the taken ground. Spent, cut, or
                // nobody left: gather again, wherever is best now.
                Turn::Over(over) => self.gather(view, squads, over.current(), &taken, rng, out),
            },
        }
    }

    /// Scores the candidates (but those in `taken`, the other pushes' targets) and starts
    /// gathering on the best (reporting `Massing`), or waits when there's nobody to push
    /// with or nothing to attack.
    fn gather(
        &self,
        view: &CommanderView<'_>,
        squads: &[OwnSquad],
        current: Option<SectorId>,
        taken: &[SectorId],
        rng: &mut Rng,
        out: &mut Decision,
    ) -> Push {
        if squads.is_empty() {
            return Push::Waiting;
        }
        let mut scores = scoring::score(
            view,
            &self.picture,
            self.tuning.memory,
            current,
            &self.tuning.weights,
        );
        scores.retain(|s| !taken.contains(&s.sector));
        let Some(target) = scoring::pick(&scores, self.tuning.tie, rng) else {
            return Push::Waiting;
        };
        let Some(staging) = scoring::staging_place(view, target) else {
            return Push::Waiting;
        };
        push::gather_on(view, squads, target, staging, out)
    }
}

impl Doctrine for Steamroller {
    fn decide(&mut self, view: &CommanderView<'_>, rng: &mut Rng, out: &mut Decision) {
        self.picture.update(view);
        let all: Vec<OwnSquad> = view.own_squads().filter(|s| !s.shaken()).collect();
        for i in 0..self.pushes.len() {
            let share: Vec<OwnSquad> = self.shares(view, &all)[i].iter().map(|s| **s).collect();
            self.pushes[i] = self.next_push(i, view, &share, &all, rng, out);
        }
        // The standing orders go to the squads as the new pushes share them.
        let shares = self.shares(view, &all);
        for (push, share) in self.pushes.iter().zip(&shares) {
            if let Some((at, everyone)) = push.standing() {
                zones::standing_orders(at, everyone, share, self.tuning.staging_size, view, out);
            }
        }
        let stagings: Vec<Vec2> = self.pushes.iter().filter_map(|p| p.staging()).collect();
        if !stagings.is_empty() {
            zones::erase_unheld(&stagings, view, out);
        }
        // One cast a decision at most: for the first push that has something to shell.
        if let Some(tuning) = self.tuning.bombard
            && let Some(cast) = self
                .pushes
                .iter()
                .filter_map(|p| p.target())
                .find_map(|target| bombard::bombard(view, tuning, target))
        {
            out.commands.push(cast);
        }
    }

    /// The first push that's gathering or attacking (the snapshot shows one).
    fn intel(&self) -> Intel {
        let push = self
            .pushes
            .iter()
            .copied()
            .find(|p| p.staging().is_some())
            .unwrap_or(Push::Waiting);
        push.intel()
    }
}

#[cfg(test)]
mod tests;
