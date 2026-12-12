//! *Feint* (plan M17): a decoy, `decoy` of its squads (the showiest: vehicles and assault
//! squads first), masses openly opposite one sector and is reported (`Massing`); the rest
//! assemble opposite the real target without a report. When the decoy is due to go in it
//! fixes its sector from a firing line instead (`Fixing`), and only then is the real push
//! reported (`Massing`), at least `warning` before it launches. Reports stay true: they
//! leave things out, they never lie. The tell: a massing too small for what was reported
//! before it, and a late second one. The counter: keep a reserve, and look before moving it.
//!
//! Efforts: `[decoy, main]`. The real target is the best-scored candidate; the decoy's the
//! best of the others, preferring one that doesn't border it (so a reserve sent there is far
//! from the real thing). With a single candidate there's nothing to feint: a plain push.

use crate::ai::effort::Effort;
use crate::ai::escort;
use crate::ai::method::Ending;
use crate::ai::push::{self, Push, Turn, zones};
use crate::ai::scoring::{self, Weighing};
use crate::ai::view::{CommanderView, OwnSquad};
use crate::ai::{Decision, Report};
use crate::content::DoctrineTuning;
use crate::core::clock::{Duration, Tick};
use crate::core::ids::SectorId;
use crate::core::math::{Scalar, Vec2};
use crate::core::rng::Rng;
use crate::forces::SquadRef;

/// What the method reads.
#[derive(Clone, Copy)]
pub struct Feint<'a> {
    pub tuning: &'a DoctrineTuning,
    pub weighing: Weighing<'a>,
    pub ending: Ending,
    pub decoy: Scalar,
    pub warning: Duration,
}

impl Feint<'_> {
    pub fn decide(
        self,
        efforts: &mut Vec<Effort>,
        view: &CommanderView<'_>,
        rng: &mut Rng,
        out: &mut Decision,
    ) {
        efforts.resize(2, Effort::Waiting);
        let all: Vec<OwnSquad> = escort::line(self.tuning, view);
        let named = efforts[0].squads();
        let decoys: Vec<OwnSquad> = all
            .iter()
            .copied()
            .filter(|s| named.contains(&s.squad))
            .collect();
        let main: Vec<OwnSquad> = all
            .iter()
            .copied()
            .filter(|s| !named.contains(&s.squad))
            .collect();
        match (&efforts[0], &efforts[1]) {
            (Effort::Waiting, Effort::Waiting) if self.ending == Ending::Continue => {
                (efforts[0], efforts[1]) = self.start(view, &all, rng, out);
            }
            // The decoy gathers: when it's due, it fixes, and the real push is reported.
            (Effort::Decoy { push: p, squads }, Effort::Assembling { target, at, .. }) => {
                let (target, at) = (*target, *at);
                // Due to go in, or with nothing left to feint with.
                let due = decoys.is_empty()
                    || !scoring::candidates(view).contains(&p.target())
                    || push::gathered(*p, self.tuning, view, &decoys).is_some();
                if due {
                    let squads = squads.clone();
                    efforts[0] = self.fix(view, *p, squads, &decoys, out);
                    efforts[1] = self.reveal(view, &main, target, at, out);
                }
            }
            (_, Effort::Pushing(p)) => {
                match super::adapt::advance(self.tuning, self.weighing, *p, view, &main, &[], out) {
                    Turn::Goes(p) => efforts[1] = Effort::Pushing(p),
                    Turn::Over(over) => {
                        out.ends.push(over);
                        efforts[0] = Effort::Waiting;
                        efforts[1] = Effort::Waiting;
                    }
                }
            }
            _ => {}
        }
        self.stand(efforts, view, &all, out);
        let targets: Vec<SectorId> = efforts.iter().rev().flat_map(Effort::targets).collect();
        super::call_in(self.tuning, self.weighing, &targets, view, out);
    }

    /// Picks the real target and the decoy's, sends the decoy to gather (`Massing`) and the
    /// rest to assemble unreported. A single candidate, or too few squads: a plain push.
    fn start(
        self,
        view: &CommanderView<'_>,
        squads: &[OwnSquad],
        rng: &mut Rng,
        out: &mut Decision,
    ) -> (Effort, Effort) {
        let scores = scoring::score(view, self.weighing, None);
        let Some(real) = super::adapt::pick(self.tuning, &scores, None, rng, out) else {
            return (Effort::Waiting, Effort::Waiting);
        };
        let Some(at) = scoring::staging_place(view, real) else {
            return (Effort::Waiting, Effort::Waiting);
        };
        let borders = |s: SectorId| {
            view.borders()
                .iter()
                .any(|b| (b.a == s && b.b == real) || (b.b == s && b.a == real))
        };
        let decoy = scores
            .iter()
            .filter(|s| s.sector != real && scoring::staging_place(view, s.sector).is_some())
            .max_by(|a, b| {
                (!borders(a.sector))
                    .cmp(&!borders(b.sector))
                    .then(a.total.total_cmp(&b.total))
                    .then(b.sector.cmp(&a.sector))
            })
            .map(|s| s.sector);
        let chosen = self.decoys(view, squads);
        let (Some(decoy), false) = (decoy, chosen.is_empty()) else {
            return (
                Effort::Waiting,
                Effort::Pushing(push::gather_on(view, squads, real, at, out)),
            );
        };
        let from = scoring::staging_place(view, decoy).unwrap_or(at);
        let mine: Vec<OwnSquad> = squads
            .iter()
            .copied()
            .filter(|s| chosen.contains(&s.squad))
            .collect();
        let gathering = push::gather_on(view, &mine, decoy, from, out);
        (
            Effort::Decoy {
                push: gathering,
                squads: chosen,
            },
            Effort::Assembling {
                target: real,
                at,
                since: view.clock(),
            },
        )
    }

    /// The decoy's squads: `decoy` of them (at least one, at least one left), the showiest
    /// first: what can't hold a house, then the shortest reach; never what lobs.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    #[allow(clippy::cast_sign_loss)] // a share of a small count
    fn decoys(self, view: &CommanderView<'_>, squads: &[OwnSquad]) -> Vec<SquadRef> {
        let mut can: Vec<&OwnSquad> = squads.iter().filter(|s| !view.lobs(s.unit)).collect();
        if can.len() < 2 {
            return Vec::new();
        }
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
        let count =
            ((self.decoy * squads.len() as Scalar).round() as usize).clamp(1, can.len() - 1);
        can[..count].iter().map(|s| s.squad).collect()
    }

    /// The decoy, due to go in, fixes its target from a firing line instead (`Fixing`).
    fn fix(
        self,
        view: &CommanderView<'_>,
        decoy: Push,
        squads: Vec<SquadRef>,
        mine: &[OwnSquad],
        out: &mut Decision,
    ) -> Effort {
        let target = decoy.target();
        let reach = mine
            .iter()
            .map(|s| view.weapon_range(s.unit))
            .fold(Scalar::INFINITY, Scalar::min);
        let line = match mine.first() {
            Some(first) if reach.is_finite() => super::firing_line(
                view,
                first,
                decoy.staging(),
                view.rally_point(target),
                self.tuning.push.fire_support.standoff * reach,
            ),
            _ => decoy.staging(),
        };
        out.reports.push(Report::Fixing { sector: target });
        Effort::Fixing {
            target,
            line,
            since: view.clock(),
            squads,
        }
    }

    /// The real push, reported now (`Massing`): it's due `warning` from now at the soonest,
    /// as if it had begun gathering `staging.min − warning` ago.
    fn reveal(
        self,
        view: &CommanderView<'_>,
        squads: &[OwnSquad],
        target: SectorId,
        at: Vec2,
        out: &mut Decision,
    ) -> Effort {
        let push = push::gather_on(view, squads, target, at, out);
        let head = self
            .tuning
            .timing
            .staging_min
            .0
            .saturating_sub(self.warning.0);
        let since = Tick(view.clock().0.saturating_sub(head));
        Effort::Pushing(match push {
            Push::Gathering {
                target,
                staging,
                armor,
                resolve,
                ..
            } => Push::Gathering {
                target,
                staging,
                since,
                armor,
                resolve,
            },
            other => other,
        })
    }

    /// The standing orders: the decoy to its gathering or firing line, the rest to theirs.
    fn stand(
        self,
        efforts: &[Effort],
        view: &CommanderView<'_>,
        all: &[OwnSquad],
        out: &mut Decision,
    ) {
        let size = self.tuning.timing.staging_size;
        let named = efforts[0].squads();
        let (decoys, main): (Vec<&OwnSquad>, Vec<&OwnSquad>) =
            all.iter().partition(|s| named.contains(&s.squad));
        let mut keep = Vec::new();
        match &efforts[0] {
            Effort::Decoy { push, .. } => {
                zones::standing_orders(push.staging(), true, &decoys, size, view, out);
                keep.push(push.staging());
            }
            Effort::Fixing { line, .. } => {
                zones::standing_orders(*line, true, &decoys, size, view, out);
                keep.push(*line);
            }
            _ => {}
        }
        match &efforts[1] {
            Effort::Assembling { at, .. } => {
                zones::standing_orders(*at, true, &main, size, view, out);
                keep.push(*at);
            }
            Effort::Pushing(p) => {
                let (at, everyone) = p.standing();
                zones::standing_orders(at, everyone, &main, size, view, out);
                keep.push(at);
            }
            _ => {}
        }
        if !keep.is_empty() {
            zones::erase_unheld(&keep, view, out);
        }
    }
}

#[cfg(test)]
mod tests;
