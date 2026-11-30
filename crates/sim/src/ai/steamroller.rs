//! *Steamroller*: massed pushes on one axis at a time (plan M8, Decision 7).
//!
//! One push at a time, as one state machine (`next_push`): **Waiting** until it has squads;
//! **Gathering** every squad in the staging zone opposite the target (reported as
//! `Massing`), until enough stand there after `staging.min`, or `staging.max` regardless;
//! **Attacking**: all but the reserve assault the target's rally point (`Attacking`); the
//! reserve, the line infantry nearest the zone's center, follows when the target's capture
//! reaches `commit.capture` (`ReserveCommitted`). The push ends when the target falls
//! (taken: the next gathering stages from the taken ground), when it's spent (its soldiers
//! left, shaken or not, below `spent` of those launched, or `attack.max` without taking it:
//! `Regrouping`), or when the target is cut off (no longer a candidate). Then it gathers
//! again on a re-scored target. New waves join the gathering, or the reserve.
//!
//! A unit goes only to a target its movement class can cross into (armor not over a ford);
//! otherwise it waits in the staging zone. Reports are always true: every `Massing` is
//! followed by `Attacking` on the same sector, no sooner than `staging.min`, or by a new
//! `Massing` when the target is cut.
//!
//! While a push gathers or goes in, it **bombards** what it sees in the target (`bombard`,
//! plan M9, Decision 10): the pre-bombardment, and fire on the defenders the push meets.

use crate::ai::picture::Picture;
use crate::ai::scoring::{self, Scores};
use crate::ai::view::{CommanderView, OwnSquad};
use crate::ai::{Decision, Doctrine, Intel, Report, Reserve};
use crate::content::DoctrineTuning;
use crate::core::clock::{Duration, Tick};
use crate::core::ids::SectorId;
use crate::core::math::{Scalar, Vec2};
use crate::core::rng::Rng;
use crate::forces::{SquadOrder, SquadRef};
use crate::orders::{Command, Order};

/// The push, one at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Push {
    /// No squads to push with (before the first wave arrives), or nothing to attack.
    Waiting,
    /// Every squad walks to the staging zone at `staging`, opposite `target`; `armor`: with
    /// vehicles that can go in.
    Gathering {
        target: SectorId,
        staging: Vec2,
        since: Tick,
        armor: bool,
    },
    /// The push goes in; the reserve waits in the staging zone until it's committed.
    Attacking {
        target: SectorId,
        staging: Vec2,
        since: Tick,
        /// Soldiers sent in (the first wave of the push, and the reserve once committed).
        launched: u32,
        reserve: Reserve,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Steamroller {
    tuning: DoctrineTuning,
    push: Push,
    picture: Picture,
}

impl Steamroller {
    pub fn new(tuning: DoctrineTuning, sectors: usize) -> Steamroller {
        Steamroller {
            tuning,
            push: Push::Waiting,
            picture: Picture::new(sectors),
        }
    }

    pub fn period(&self) -> Duration {
        self.tuning.period
    }

    pub fn push(&self) -> Push {
        self.push
    }

    pub fn picture(&self) -> &Picture {
        &self.picture
    }

    /// The scores of every candidate as the next decision would weigh them.
    pub fn explain(&self, view: &CommanderView<'_>) -> Vec<Scores> {
        let mut picture = self.picture.clone();
        picture.update(view);
        scoring::score(
            view,
            &picture,
            self.tuning.memory,
            self.target(),
            &self.tuning.weights,
        )
    }

    fn target(&self) -> Option<SectorId> {
        match self.push {
            Push::Waiting => None,
            Push::Gathering { target, .. } | Push::Attacking { target, .. } => Some(target),
        }
    }

    /// Every transition of the push, in one place: the next state, the commands of the
    /// transition and its reports.
    fn next_push(&self, view: &CommanderView<'_>, rng: &mut Rng, out: &mut Decision) -> Push {
        let squads: Vec<OwnSquad> = view.own_squads().filter(|s| !s.shaken()).collect();
        let candidates = scoring::candidates(view);
        let now = view.clock();
        match self.push {
            Push::Waiting => self.gather(view, &squads, None, rng, out),
            Push::Gathering { target, .. }
                if squads.is_empty() || !candidates.contains(&target) =>
            {
                // Cut (or nobody left to push with): gather again, wherever is best now.
                self.gather(view, &squads, Some(target), rng, out)
            }
            Push::Gathering {
                target,
                staging,
                since,
                ..
            } => {
                let elapsed = now.0.saturating_sub(since.0);
                let mut here: Vec<&OwnSquad> = squads
                    .iter()
                    .filter(|s| zones::in_zone(staging, s.centroid, self.tuning.staging_size))
                    .collect();
                #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
                #[allow(clippy::cast_sign_loss)] // a share of a small count
                let needed = (self.tuning.launch * squads.len() as Scalar).ceil() as usize;
                let late = elapsed >= self.tuning.staging_max.0;
                let due =
                    (elapsed >= self.tuning.staging_min.0 && here.len() >= needed.max(1)) || late;
                if !due {
                    return self.push;
                }
                if here.is_empty() {
                    // Late, and nobody made it to the zone: the push goes from where it is.
                    here = squads.iter().collect();
                }
                self.launch(view, &here, target, staging, out)
                    .unwrap_or(self.push)
            }
            Push::Attacking { target, .. } if view.sector(target).holder == view.side() => {
                // Taken: on to the next, staging from the taken ground.
                self.gather(view, &squads, None, rng, out)
            }
            Push::Attacking { target, .. } if !candidates.contains(&target) => {
                self.gather(view, &squads, Some(target), rng, out)
            }
            Push::Attacking {
                target,
                staging,
                since,
                launched,
                reserve,
            } => {
                let goal = view.rally_point(target);
                // Shaken squads count: they rally and go back to the push.
                let fighting: u32 = view
                    .own_squads()
                    .filter(|s| s.order == SquadOrder::Assault { to: goal })
                    .map(|s| s.soldiers)
                    .sum();
                #[allow(clippy::cast_precision_loss)] // soldier counts are small
                let spent = (fighting as Scalar) < self.tuning.spent * launched as Scalar
                    || now.0.saturating_sub(since.0) >= self.tuning.attack_max.0;
                if spent {
                    out.reports.push(Report::Regrouping);
                    return self.gather(view, &squads, Some(target), rng, out);
                }
                let commit = reserve == Reserve::Held
                    && view.sector(target).capture >= self.tuning.commit_capture;
                if !commit {
                    return self.push;
                }
                let zone = zones::zone_at(view, staging);
                let mut followed = 0;
                for s in &squads {
                    let held =
                        zone.is_some_and(|z| s.order == SquadOrder::HoldZone { zone: z.zone });
                    if held && scoring::reaches(view, view.unit(s.unit).movement, target) {
                        out.commands.push(assault(s.squad, goal));
                        followed += s.soldiers;
                    }
                }
                out.reports
                    .push(Report::ReserveCommitted { sector: target });
                Push::Attacking {
                    target,
                    staging,
                    since,
                    launched: launched + followed,
                    reserve: Reserve::Committed,
                }
            }
        }
    }

    /// Scores the candidates and starts gathering on the best (reporting `Massing`), or
    /// waits when there's nobody to push with or nothing to attack.
    fn gather(
        &self,
        view: &CommanderView<'_>,
        squads: &[OwnSquad],
        current: Option<SectorId>,
        rng: &mut Rng,
        out: &mut Decision,
    ) -> Push {
        if squads.is_empty() {
            return Push::Waiting;
        }
        let scores = scoring::score(
            view,
            &self.picture,
            self.tuning.memory,
            current,
            &self.tuning.weights,
        );
        let Some(target) = scoring::pick(&scores, self.tuning.tie, rng) else {
            return Push::Waiting;
        };
        let Some(staging) = scoring::staging_place(view, target) else {
            return Push::Waiting;
        };
        let armor = squads.iter().any(|s| {
            let unit = view.unit(s.unit);
            unit.armored() && scoring::reaches(view, unit.movement, target)
        });
        out.reports.push(Report::Massing {
            sector: target,
            at: staging,
            armor,
        });
        Push::Gathering {
            target,
            staging,
            since: view.clock(),
            armor,
        }
    }

    /// Sends all but the reserve of the squads `here` (those in the zone) in, reporting
    /// `Attacking`. `None` when none of them can go (they keep gathering).
    fn launch(
        &self,
        view: &CommanderView<'_>,
        here: &[&OwnSquad],
        target: SectorId,
        staging: Vec2,
        out: &mut Decision,
    ) -> Option<Push> {
        let (mut can, cannot): (Vec<&OwnSquad>, Vec<&OwnSquad>) = here
            .iter()
            .copied()
            .partition(|s| scoring::reaches(view, view.unit(s.unit).movement, target));
        if can.is_empty() {
            return None;
        }
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        #[allow(clippy::cast_sign_loss)] // a share of a small count
        let reserve = ((self.tuning.reserve * here.len() as Scalar).round() as usize)
            .saturating_sub(cannot.len());
        // The reserve: line infantry (unarmored, the longest reach) nearest the center;
        // armor and short-range assault squads go first.
        can.sort_by(|a, b| {
            let (ua, ub) = (view.unit(a.unit), view.unit(b.unit));
            ua.armored()
                .cmp(&ub.armored())
                .then(
                    view.weapon_range(b.unit)
                        .total_cmp(&view.weapon_range(a.unit)),
                )
                .then(
                    (a.centroid - staging)
                        .length_squared()
                        .total_cmp(&(b.centroid - staging).length_squared()),
                )
        });
        let held = can
            .iter()
            .take(reserve)
            .filter(|s| !view.unit(s.unit).armored())
            .count()
            .min(can.len() - 1);
        let goal = view.rally_point(target);
        let mut launched = 0;
        for s in &can[held..] {
            out.commands.push(assault(s.squad, goal));
            launched += s.soldiers;
        }
        out.reports.push(Report::Attacking { sector: target });
        Some(Push::Attacking {
            target,
            staging,
            since: view.clock(),
            launched,
            reserve: Reserve::Held,
        })
    }
}

impl Doctrine for Steamroller {
    fn decide(&mut self, view: &CommanderView<'_>, rng: &mut Rng, out: &mut Decision) {
        self.picture.update(view);
        self.push = self.next_push(view, rng, out);
        zones::standing_orders(self.push, self.tuning.staging_size, view, out);
        if let (Some(target), Some(tuning)) = (self.target(), self.tuning.bombard)
            && let Some(cast) = bombard::bombard(view, tuning, target)
        {
            out.commands.push(cast);
        }
    }

    fn intel(&self) -> Intel {
        match self.push {
            Push::Waiting => Intel::Quiet,
            Push::Gathering {
                target,
                staging,
                armor,
                ..
            } => Intel::Massing {
                sector: target,
                at: staging,
                armor,
            },
            Push::Attacking {
                target,
                staging,
                reserve,
                ..
            } => Intel::Attacking {
                sector: target,
                from: staging,
                reserve,
            },
        }
    }
}

fn assault(squad: SquadRef, to: Vec2) -> Command {
    Command::new(Order::Assault { squad, to })
}

mod bombard;
mod zones;

#[cfg(test)]
mod tests;
