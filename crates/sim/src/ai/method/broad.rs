//! *Broad front* (plan M17): a push on every sector it can attack, at once, up to `most`;
//! no reserve (its doctrine's `push.reserve` is 0). The pressure is everywhere, so a thin
//! line breaks; but it's all in: surviving the first push means winning.
//!
//! Its squads stay with their push: those assaulting a push's target, and those holding a
//! push's staging zone. Everyone else (a new wave) goes to the attack that got furthest
//! (the highest capture), straight in; while none is attacking yet, to the nearest
//! gathering with room. The pushes go in rounds: a new one opens only once every push of
//! the last round is over, and then it masses on every sector again. Reports are always
//! true: each push reports its `Massing` and `Attacking`, so the radio fills with massings
//! at once: the tell.

use crate::ai::Decision;
use crate::ai::effort::Effort;
use crate::ai::escort;
use crate::ai::method::Ending;
use crate::ai::push::{self, Push, Turn, zones};
use crate::ai::scoring::{self, Weighing};
use crate::ai::view::{CommanderView, OwnSquad};
use crate::content::DoctrineTuning;
use crate::core::ids::SectorId;
use crate::core::math::{Scalar, Vec2};
use crate::core::rng::Rng;
use crate::forces::SquadOrder;

/// What the method reads: the doctrine, what the commander remembers, and how many pushes
/// it runs at most.
#[derive(Clone, Copy)]
pub struct Broad<'a> {
    pub tuning: &'a DoctrineTuning,
    pub weighing: Weighing<'a>,
    pub ending: Ending,
    pub most: usize,
}

impl Broad<'_> {
    /// One decision: as many pushes as there are sectors to attack (up to `most`), each
    /// moving on; the squads get their standing orders; at most one bombardment.
    pub fn decide(
        self,
        efforts: &mut Vec<Effort>,
        view: &CommanderView<'_>,
        rng: &mut Rng,
        out: &mut Decision,
    ) {
        let all: Vec<OwnSquad> = escort::line(self.tuning, view);
        // Never more pushes than squads to push with.
        let fronts = scoring::candidates(view)
            .len()
            .clamp(1, self.most)
            .min(all.len().max(1));
        while efforts.len() < fronts {
            efforts.push(Effort::Waiting);
        }
        while efforts.len() > fronts && efforts.last() == Some(&Effort::Waiting) {
            efforts.pop();
        }
        // New pushes open together, once every push of the last round is over.
        let round = efforts.iter().all(|e| e.push().is_none());
        for i in 0..efforts.len() {
            let share = shares(efforts, view, &all)[i].clone();
            efforts[i] = self.next(efforts, i, round, view, &share, &all, rng, out);
        }
        let shares = shares(efforts, view, &all);
        let size = self.tuning.timing.staging_size;
        for (effort, share) in efforts.iter().zip(&shares) {
            let Some(p) = effort.push() else { continue };
            let refs: Vec<&OwnSquad> = share.iter().collect();
            match p {
                Push::Gathering { staging, .. } => {
                    zones::standing_orders(staging, true, &refs, size, view, out);
                }
                Push::Baiting { staging, .. } => {
                    zones::standing_orders(staging, false, &refs, size, view, out);
                }
                // Everyone it gets goes straight in, but what fires from behind.
                Push::Attacking { target, .. } => {
                    let goal = view.rally_point(target);
                    for s in share {
                        let going = s.order == SquadOrder::Assault { to: goal };
                        if !going && !view.lobs(s.unit) {
                            out.commands.push(push::assault(s.squad, goal));
                        }
                    }
                }
            }
        }
        let stagings: Vec<Vec2> = efforts
            .iter()
            .filter_map(Effort::push)
            .map(Push::staging)
            .collect();
        if !stagings.is_empty() {
            zones::erase_unheld(&stagings, view, out);
        }
        let targets: Vec<SectorId> = efforts
            .iter()
            .filter_map(Effort::push)
            .map(Push::target)
            .collect();
        super::call_in(self.tuning, self.weighing, &targets, view, out);
    }

    #[allow(clippy::too_many_arguments)]
    fn next(
        self,
        efforts: &[Effort],
        i: usize,
        round: bool,
        view: &CommanderView<'_>,
        squads: &[OwnSquad],
        all: &[OwnSquad],
        rng: &mut Rng,
        out: &mut Decision,
    ) -> Effort {
        let taken: Vec<SectorId> = efforts
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .flat_map(|(_, e)| e.targets())
            .collect();
        match &efforts[i] {
            Effort::Waiting if self.ending == Ending::Continue && round && !all.is_empty() => {
                self.gather(view, all, &taken, rng, out)
            }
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
                Turn::Over(over) => {
                    out.ends.push(over);
                    Effort::Waiting
                }
            },
            other => other.clone(),
        }
    }

    /// A gathering on the best candidate no other push is on (`Massing`), or `Waiting`.
    fn gather(
        self,
        view: &CommanderView<'_>,
        squads: &[OwnSquad],
        taken: &[SectorId],
        rng: &mut Rng,
        out: &mut Decision,
    ) -> Effort {
        let mut scores = scoring::score(view, self.weighing, None);
        scores.retain(|s| !taken.contains(&s.sector));
        let Some(sector) = super::adapt::pick(self.tuning, &scores, None, rng, out) else {
            return Effort::Waiting;
        };
        let Some(staging) = scoring::staging_place(view, sector) else {
            return Effort::Waiting;
        };
        Effort::Pushing(push::gather_on(view, squads, sector, staging, out))
    }
}

/// Each push's squads: those assaulting its target and those holding its staging zone stay
/// with it; everyone else goes to the attack with the highest capture, or (none attacking)
/// to the nearest gathering with room (an even share).
fn shares(efforts: &[Effort], view: &CommanderView<'_>, squads: &[OwnSquad]) -> Vec<Vec<OwnSquad>> {
    let pushes: Vec<Option<Push>> = efforts.iter().map(Effort::push).collect();
    let mut shares: Vec<Vec<OwnSquad>> = vec![Vec::new(); pushes.len()];
    let zones: Vec<Option<crate::zones::ZoneRef>> = pushes
        .iter()
        .map(|p| p.and_then(|p| zones::zone_at(view, p.staging()).map(|z| z.zone)))
        .collect();
    let mut free: Vec<OwnSquad> = Vec::new();
    for s in squads {
        let mine = pushes
            .iter()
            .zip(&zones)
            .position(|(p, zone)| match (p, s.order) {
                (Some(Push::Attacking { target, .. }), SquadOrder::Assault { to }) => {
                    to == view.rally_point(*target)
                }
                (Some(_), order) => zone.is_some() && order.zone() == *zone,
                (None, _) => false,
            });
        match mine {
            Some(i) => shares[i].push(*s),
            None => free.push(*s),
        }
    }
    let furthest = pushes
        .iter()
        .enumerate()
        .filter_map(|(i, p)| match p {
            Some(Push::Attacking { target, .. }) => Some((i, view.sector(*target).capture)),
            _ => None,
        })
        .fold(None, |best: Option<(usize, Scalar)>, (i, c)| match best {
            Some((_, b)) if b >= c => best,
            _ => Some((i, c)),
        });
    if let Some((i, _)) = furthest {
        shares[i].extend(free);
        return shares;
    }
    let active = pushes.iter().filter(|p| p.is_some()).count();
    if active == 0 {
        return shares;
    }
    let room = squads.len().div_ceil(active);
    for s in free {
        let nearest = pushes
            .iter()
            .enumerate()
            .filter(|(i, _)| shares[*i].len() < room)
            .filter_map(|(i, p)| p.map(|p| (i, (s.centroid - p.staging()).length_squared())))
            .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))
            .map(|(i, _)| i);
        if let Some(i) = nearest {
            shares[i].push(s);
        }
    }
    shares
}

#[cfg(test)]
mod tests;
