//! *Recon in force*: probe, then strike where the line gave least.
//!
//! **Probing:** the commander scores the candidates as *Steamroller* would and sends a probe
//! of `squads` squads at each of the best `width` (`Probing` for each): line infantry,
//! nearest the target's staging place, never more than half of its squads. The probes
//! assault the target's rally point; the rest of the force (and every new wave) assembles in
//! the zone at its own staging point nearest the probes' staging places. The probing ends
//! when every probe has its answer (it reached its target, lost soldiers, saw the enemy
//! there, is spent or cut off) or after `time`.
//!
//! **Striking:** each probed target still a candidate gets a resistance: the share of its
//! probe's soldiers lost, the enemy seen in and around it against the most of any probed
//! target, less the capture its probe reached, each by its weight. Everything masses
//! opposite the one that resisted least (`Massing`; the rng breaks ties within `tie`) and
//! goes in as one push (`ai::push`): the launch, the reserve and the bombardment as
//! *Steamroller*'s. A probe that took its target opened a gap: the strike goes through it, at
//! the best candidate beyond. When the push is over (taken, spent or cut), the commander
//! probes again from wherever its line now runs.
//!
//! Reports are always true: each `Probing` names a sector a probe goes at, and every
//! `Massing` is followed by `Attacking` on the same sector, or by a new probing when the
//! target is cut. The snapshot's intel is the strike's; probes are only on the radio.

use crate::ai::picture::Picture;
use crate::ai::push::{self, Push, Turn, bombard, zones};
use crate::ai::scoring::{self, Scores};
use crate::ai::view::{CommanderView, OwnSquad};
use crate::ai::{Decision, Doctrine, Intel, Report};
use crate::content::{DoctrineTuning, Probing};
use crate::core::clock::{Duration, Tick};
use crate::core::ids::SectorId;
use crate::core::math::{Scalar, Vec2};
use crate::core::rng::Rng;
use crate::forces::SquadRef;

/// What the commander is doing.
#[derive(Clone, Debug, PartialEq)]
pub enum Effort {
    /// No squads yet, or nothing to attack.
    Waiting,
    /// Probes go in; everyone else assembles at `assembly`.
    Probing {
        since: Tick,
        assembly: Vec2,
        probes: Vec<Probe>,
    },
    /// Everything at the weakest spot.
    Striking(Push),
}

/// One probe: a few squads sent at one candidate.
#[derive(Clone, Debug, PartialEq)]
pub struct Probe {
    pub target: SectorId,
    pub squads: Vec<SquadRef>,
    /// Soldiers sent in.
    pub launched: u32,
}

/// What a probe found, so far.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Finding {
    target: SectorId,
    /// The share of its soldiers lost, 0–1.
    lost: Scalar,
    /// The enemy remembered in and around its target.
    threat: Scalar,
    /// Its target's capture, 0–1.
    capture: Scalar,
    taken: bool,
    /// Whether it has its answer.
    answered: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReconInForce {
    tuning: DoctrineTuning,
    probing: Probing,
    effort: Effort,
    picture: Picture,
}

impl ReconInForce {
    pub fn new(tuning: DoctrineTuning, probing: Probing, sectors: usize) -> ReconInForce {
        ReconInForce {
            tuning,
            probing,
            effort: Effort::Waiting,
            picture: Picture::new(sectors),
        }
    }

    pub fn period(&self) -> Duration {
        self.tuning.period
    }

    pub fn effort(&self) -> &Effort {
        &self.effort
    }

    pub fn picture(&self) -> &Picture {
        &self.picture
    }

    /// The scores of every candidate as the next probing would weigh them.
    pub fn explain(&self, view: &CommanderView<'_>) -> Vec<Scores> {
        let mut picture = self.picture.clone();
        picture.update(view);
        scoring::score(
            view,
            &picture,
            self.tuning.memory,
            None,
            &self.tuning.weights,
        )
    }

    /// Sends the probes at the best-scored candidates and assembles the rest, or strikes
    /// the best straight away with too few squads to probe. `Waiting` with nothing to
    /// attack.
    fn probe(
        &self,
        view: &CommanderView<'_>,
        squads: &[OwnSquad],
        rng: &mut Rng,
        out: &mut Decision,
    ) -> Effort {
        if squads.is_empty() {
            return Effort::Waiting;
        }
        let mut scores = scoring::score(
            view,
            &self.picture,
            self.tuning.memory,
            None,
            &self.tuning.weights,
        );
        scores.retain(|s| scoring::staging_place(view, s.sector).is_some());
        scores.sort_by(|a, b| b.total.total_cmp(&a.total).then(a.sector.cmp(&b.sector)));
        // Probes are line infantry; never more than half the force.
        let mut free: Vec<&OwnSquad> = squads
            .iter()
            .filter(|s| !view.unit(s.unit).armored())
            .collect();
        let mut room = squads.len() / 2;
        let mut probes = Vec::new();
        for s in scores.iter().take(self.probing.width) {
            let size = self.probing.squads.min(room);
            if size == 0 || free.len() < size {
                break;
            }
            let Some(from) = scoring::staging_place(view, s.sector) else {
                continue;
            };
            // The longest reach first, then the nearest to where the probe sets off.
            free.sort_by(|a, b| {
                view.weapon_range(b.unit)
                    .total_cmp(&view.weapon_range(a.unit))
                    .then(
                        (a.centroid - from)
                            .length_squared()
                            .total_cmp(&(b.centroid - from).length_squared()),
                    )
            });
            let sent: Vec<&OwnSquad> = free.drain(..size).collect();
            let goal = view.rally_point(s.sector);
            for q in &sent {
                out.commands.push(push::assault(q.squad, goal));
            }
            out.reports.push(Report::Probing { sector: s.sector });
            room -= size;
            probes.push(Probe {
                target: s.sector,
                squads: sent.iter().map(|q| q.squad).collect(),
                launched: sent.iter().map(|q| q.soldiers).sum(),
            });
        }
        if probes.is_empty() {
            // Too few to probe with: at the best, as *Steamroller* would.
            return match scoring::pick(&scores, self.tuning.tie, rng) {
                Some(target) => strike(view, squads, target, out),
                None => Effort::Waiting,
            };
        }
        let Some(assembly) = assembly(view, &probes) else {
            return Effort::Waiting;
        };
        Effort::Probing {
            since: view.clock(),
            assembly,
            probes,
        }
    }

    /// What each probe found so far, in probe order.
    fn findings(&self, view: &CommanderView<'_>, probes: &[Probe]) -> Vec<Finding> {
        let me = view.side();
        let candidates = scoring::candidates(view);
        probes
            .iter()
            .map(|p| {
                let mine: Vec<OwnSquad> = view
                    .own_squads()
                    .filter(|s| p.squads.contains(&s.squad))
                    .collect();
                let left: u32 = mine.iter().map(|s| s.soldiers).sum();
                #[allow(clippy::cast_precision_loss)] // soldier counts are small
                let lost = if p.launched > 0 {
                    (1.0 - left as Scalar / p.launched as Scalar).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let threat = scoring::threat(view, &self.picture, self.tuning.memory, p.target);
                let state = view.sector(p.target);
                let taken = state.holder == me;
                let arrived = mine.iter().any(|s| view.sector_at(s.centroid) == p.target);
                #[allow(clippy::cast_precision_loss)]
                let spent = (left as Scalar) < self.tuning.spent * p.launched as Scalar;
                let cut = !taken && !candidates.contains(&p.target);
                Finding {
                    target: p.target,
                    lost,
                    threat,
                    capture: if taken { 1.0 } else { state.capture },
                    taken,
                    answered: taken || cut || spent || arrived || lost > 0.0 || threat > 0.0,
                }
            })
            .collect()
    }

    /// Where to strike after a probing: beyond a probe that took its target, or the probed
    /// candidate that resisted least, or (every probed target cut off) the best-scored one.
    fn weakest(
        &self,
        view: &CommanderView<'_>,
        findings: &[Finding],
        rng: &mut Rng,
    ) -> Option<SectorId> {
        let candidates = scoring::candidates(view);
        let scores = scoring::score(
            view,
            &self.picture,
            self.tuning.memory,
            None,
            &self.tuning.weights,
        );
        if let Some(gap) = findings.iter().find(|f| f.taken) {
            // Through the gap: the best candidate bordering the taken sector.
            let beyond: Vec<Scores> = scores
                .iter()
                .copied()
                .filter(|s| {
                    view.borders().iter().any(|b| {
                        (b.a == gap.target && b.b == s.sector)
                            || (b.b == gap.target && b.a == s.sector)
                    })
                })
                .collect();
            if let Some(target) = scoring::pick(&beyond, self.tuning.tie, rng) {
                return Some(target);
            }
        }
        let open: Vec<&Finding> = findings
            .iter()
            .filter(|f| candidates.contains(&f.target))
            .collect();
        if open.is_empty() {
            return scoring::pick(&scores, self.tuning.tie, rng);
        }
        let most = open.iter().map(|f| f.threat).fold(0.0, Scalar::max);
        let weights = self.probing.resistance;
        // Least resistance first: as scores, the higher the better.
        let ranked: Vec<Scores> = open
            .iter()
            .map(|f| {
                let seen = if most > 0.0 { f.threat / most } else { 0.0 };
                let resistance =
                    weights.losses * f.lost + weights.seen * seen - weights.progress * f.capture;
                Scores {
                    sector: f.target,
                    weakness: 0.0,
                    depth: 0.0,
                    reach: 0.0,
                    persistence: 0.0,
                    total: -resistance,
                }
            })
            .collect();
        scoring::pick(&ranked, self.tuning.tie, rng)
    }
}

impl Doctrine for ReconInForce {
    fn decide(&mut self, view: &CommanderView<'_>, rng: &mut Rng, out: &mut Decision) {
        self.picture.update(view);
        let all: Vec<OwnSquad> = view.own_squads().filter(|s| !s.shaken()).collect();
        let now = view.clock();
        let next = match &self.effort {
            Effort::Waiting => self.probe(view, &all, rng, out),
            Effort::Probing { since, probes, .. } => {
                let findings = self.findings(view, probes);
                let over = now.0.saturating_sub(since.0) >= self.probing.time.0
                    || findings.iter().any(|f| f.taken)
                    || findings.iter().all(|f| f.answered);
                if over {
                    match self.weakest(view, &findings, rng) {
                        Some(target) => strike(view, &all, target, out),
                        None => Effort::Waiting,
                    }
                } else {
                    self.effort.clone()
                }
            }
            Effort::Striking(p) => match push::advance(*p, &self.tuning, view, &all, out) {
                Turn::Goes(p) => Effort::Striking(p),
                // Over: feel out the line again from where it now runs.
                Turn::Over(_) => self.probe(view, &all, rng, out),
            },
        };
        self.effort = next;
        let everyone: Vec<&OwnSquad> = all.iter().collect();
        match &self.effort {
            Effort::Waiting => {}
            Effort::Probing {
                assembly, probes, ..
            } => {
                let main: Vec<&OwnSquad> = all
                    .iter()
                    .filter(|s| !probes.iter().any(|p| p.squads.contains(&s.squad)))
                    .collect();
                zones::standing_orders(*assembly, true, &main, self.tuning.staging_size, view, out);
                zones::erase_unheld(&[*assembly], view, out);
            }
            Effort::Striking(p) => {
                if let Some((at, all_in)) = p.standing() {
                    zones::standing_orders(
                        at,
                        all_in,
                        &everyone,
                        self.tuning.staging_size,
                        view,
                        out,
                    );
                    zones::erase_unheld(&[at], view, out);
                }
                if let Some(tuning) = self.tuning.bombard
                    && let Some(target) = p.target()
                    && let Some(cast) = bombard::bombard(view, tuning, target)
                {
                    out.commands.push(cast);
                }
            }
        }
    }

    fn intel(&self) -> Intel {
        match &self.effort {
            Effort::Waiting | Effort::Probing { .. } => Intel::Quiet,
            Effort::Striking(p) => p.intel(),
        }
    }
}

/// Where the main body waits: its own staging point nearest the middle of the probes'
/// staging places (ties: the lower sector).
#[allow(clippy::cast_precision_loss)] // a few probes
fn assembly(view: &CommanderView<'_>, probes: &[Probe]) -> Option<Vec2> {
    let froms: Vec<Vec2> = probes
        .iter()
        .filter_map(|p| scoring::staging_place(view, p.target))
        .collect();
    if froms.is_empty() {
        return None;
    }
    let middle = froms.iter().fold(Vec2::ZERO, |s, &p| s + p) / froms.len() as Scalar;
    let me = view.side();
    view.sectors()
        .filter(|&s| view.sector(s).holder == me)
        .map(|s| view.staging_point(s))
        .min_by(|a, b| {
            (*a - middle)
                .length_squared()
                .total_cmp(&(*b - middle).length_squared())
        })
}

/// A gathering on `target` (`Massing`); `Waiting` when there's no staging place.
fn strike(
    view: &CommanderView<'_>,
    squads: &[OwnSquad],
    target: SectorId,
    out: &mut Decision,
) -> Effort {
    match scoring::staging_place(view, target) {
        Some(staging) => Effort::Striking(push::gather_on(view, squads, target, staging, out)),
        None => Effort::Waiting,
    }
}

#[cfg(test)]
mod tests;
