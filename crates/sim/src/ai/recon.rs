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
//! opposite the one that resisted least (`Massing`; within `tie` of it, the best-scored) and
//! goes in as one push (`ai::push`): the launch, the reserve and the bombardment as
//! *Steamroller*'s. A probe that took its target opened a gap: the strike goes through it, at
//! the best candidate beyond. When the push is over (taken, spent or cut), the commander
//! probes again from wherever its line now runs.
//!
//! **Fronts:** a mission may give the attack more fronts than the main one
//! (`attack.fronts`). Each front is its own effort, with the squads that came in on it: its
//! own probes, assembly and strike, never at another effort's target, and only at sectors
//! next to its ground (the sectors its side holds where its squads stand), so a front's
//! effort doesn't reach across its side's ground to another front's end. A front that
//! hasn't opened has no squads and waits.
//!
//! It feels **forward only**: an effort probes and strikes sectors fewer steps from the
//! enemy's home than any of its ground, while there are such; an empty sector off to the
//! side or behind isn't a weak spot worth a push.
//!
//! Reports are always true: each `Probing` names a sector a probe goes at, and every
//! `Massing` is followed by `Attacking` on the same sector, or by a new probing when the
//! target is cut. The snapshot's intel is the first strike's; probes are only on the radio.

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

/// What one front's squads are doing.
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

impl Effort {
    /// The sectors it's going at: its probes' targets, or its strike's.
    fn targets(&self) -> Vec<SectorId> {
        match self {
            Effort::Waiting => Vec::new(),
            Effort::Probing { probes, .. } => probes.iter().map(|p| p.target).collect(),
            Effort::Striking(p) => p.target().into_iter().collect(),
        }
    }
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
    /// One per front: the main one first.
    efforts: Vec<Effort>,
    picture: Picture,
}

impl ReconInForce {
    /// For an attack with `fronts` fronts (at least the main one).
    pub fn new(
        tuning: DoctrineTuning,
        probing: Probing,
        fronts: usize,
        sectors: usize,
    ) -> ReconInForce {
        ReconInForce {
            tuning,
            probing,
            efforts: vec![Effort::Waiting; fronts.max(1)],
            picture: Picture::new(sectors),
        }
    }

    pub fn period(&self) -> Duration {
        self.tuning.period
    }

    /// The main front's effort.
    pub fn effort(&self) -> &Effort {
        &self.efforts[0]
    }

    /// Every front's effort, the main one first.
    pub fn efforts(&self) -> &[Effort] {
        &self.efforts
    }

    /// The sectors the other efforts than `i` are going at.
    fn taken(&self, i: usize) -> Vec<SectorId> {
        self.efforts
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .flat_map(|(_, e)| e.targets())
            .collect()
    }

    /// The candidates scored with `reach` from `squads`, but those in `taken` and those
    /// not next to the effort's ground.
    fn scores(
        &self,
        view: &CommanderView<'_>,
        squads: &[OwnSquad],
        taken: &[SectorId],
    ) -> Vec<Scores> {
        let ground = ground(view, squads);
        let mut scores = scoring::score_around(
            view,
            &self.picture,
            self.tuning.memory,
            None,
            &self.tuning.weights,
            scoring::center_of(squads),
        );
        scores.retain(|s| !taken.contains(&s.sector) && borders(view, s.sector, &ground));
        // Forward only: nearer the enemy's home than any of its ground, while there's such.
        let steps = scoring::steps_to_enemy_home(view);
        let here = ground
            .iter()
            .filter_map(|g| steps[g.index()])
            .min()
            .unwrap_or(u32::MAX);
        let forward = |s: &Scores| steps[s.sector.index()].is_some_and(|n| n < here);
        if scores.iter().any(forward) {
            scores.retain(forward);
        }
        scores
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
        taken: &[SectorId],
        rng: &mut Rng,
        out: &mut Decision,
    ) -> Effort {
        if squads.is_empty() {
            return Effort::Waiting;
        }
        let mut scores = self.scores(view, squads, taken);
        scores.retain(|s| scoring::staging_place(view, s.sector).is_some());
        scores.sort_by(|a, b| b.total.total_cmp(&a.total).then(a.sector.cmp(&b.sector)));
        // Probes are line infantry (not armor, nor what fires from behind); never more than
        // half the force.
        let mut free: Vec<&OwnSquad> = squads
            .iter()
            .filter(|s| !view.unit(s.unit).armored() && !view.lobs(s.unit))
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
        squads: &[OwnSquad],
        taken: &[SectorId],
        rng: &mut Rng,
    ) -> Option<SectorId> {
        let candidates: Vec<SectorId> = scoring::candidates(view)
            .into_iter()
            .filter(|c| !taken.contains(c))
            .collect();
        let scores = self.scores(view, squads, taken);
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
        let resistance = |f: &Finding| {
            let seen = if most > 0.0 { f.threat / most } else { 0.0 };
            weights.losses * f.lost + weights.seen * seen - weights.progress * f.capture
        };
        let least = open
            .iter()
            .map(|f| resistance(f))
            .fold(Scalar::INFINITY, Scalar::min);
        // Within `tie` of the least: the one the scores like best (deepest toward the enemy's
        // home, nearest), so equally open spots don't send the strike sideways.
        let score_of = |t: SectorId| {
            scores
                .iter()
                .find(|s| s.sector == t)
                .map_or(Scalar::NEG_INFINITY, |s| s.total)
        };
        open.iter()
            .filter(|f| resistance(f) - least <= self.tuning.tie)
            .max_by(|a, b| {
                score_of(a.target)
                    .total_cmp(&score_of(b.target))
                    .then(b.target.cmp(&a.target))
            })
            .map(|f| f.target)
    }
}

impl ReconInForce {
    /// The next state of effort `i`, with its `squads` (none shaken).
    fn next(
        &self,
        i: usize,
        view: &CommanderView<'_>,
        squads: &[OwnSquad],
        rng: &mut Rng,
        out: &mut Decision,
    ) -> Effort {
        let taken = self.taken(i);
        match &self.efforts[i] {
            Effort::Waiting => self.probe(view, squads, &taken, rng, out),
            Effort::Probing { since, probes, .. } => {
                let findings = self.findings(view, probes);
                let over = view.clock().0.saturating_sub(since.0) >= self.probing.time.0
                    || findings.iter().any(|f| f.taken)
                    || findings.iter().all(|f| f.answered);
                if !over {
                    return self.efforts[i].clone();
                }
                match self.weakest(view, &findings, squads, &taken, rng) {
                    Some(target) => strike(view, squads, target, out),
                    None => Effort::Waiting,
                }
            }
            Effort::Striking(p) => match push::advance(*p, &self.tuning, view, squads, out) {
                Turn::Goes(p) => Effort::Striking(p),
                // Over: feel out the line again from where it now runs.
                Turn::Over(_) => self.probe(view, squads, &taken, rng, out),
            },
        }
    }
}

impl Doctrine for ReconInForce {
    fn decide(&mut self, view: &CommanderView<'_>, rng: &mut Rng, out: &mut Decision) {
        self.picture.update(view);
        let all: Vec<OwnSquad> = view.own_squads().filter(|s| !s.shaken()).collect();
        // Each front's squads (a squad of a front this doctrine doesn't know joins the main).
        let fronts = self.efforts.len();
        let effort_of = |s: &OwnSquad| {
            if s.front.index() < fronts {
                s.front.index()
            } else {
                0
            }
        };
        let of = |i: usize| -> Vec<OwnSquad> {
            all.iter().copied().filter(|s| effort_of(s) == i).collect()
        };
        for i in 0..fronts {
            let squads = of(i);
            self.efforts[i] = self.next(i, view, &squads, rng, out);
        }
        let mut keep: Vec<Vec2> = Vec::new();
        for (i, effort) in self.efforts.iter().enumerate() {
            let squads = of(i);
            match effort {
                Effort::Waiting => {}
                Effort::Probing {
                    assembly, probes, ..
                } => {
                    let main: Vec<&OwnSquad> = squads
                        .iter()
                        .filter(|s| !probes.iter().any(|p| p.squads.contains(&s.squad)))
                        .collect();
                    let size = self.tuning.staging_size;
                    zones::standing_orders(*assembly, true, &main, size, view, out);
                    keep.push(*assembly);
                }
                Effort::Striking(p) => {
                    if let Some((at, all_in)) = p.standing() {
                        let everyone: Vec<&OwnSquad> = squads.iter().collect();
                        let size = self.tuning.staging_size;
                        zones::standing_orders(at, all_in, &everyone, size, view, out);
                        keep.push(at);
                    }
                }
            }
        }
        if !keep.is_empty() {
            zones::erase_unheld(&keep, view, out);
        }
        // One cast a decision at most: for the first strike that has something to shell.
        if let Some(tuning) = self.tuning.bombard
            && let Some(cast) = self
                .efforts
                .iter()
                .filter_map(|e| match e {
                    Effort::Striking(p) => p.target(),
                    _ => None,
                })
                .find_map(|target| bombard::bombard(view, tuning, target))
        {
            out.commands.push(cast);
        }
    }

    /// The first strike (the snapshot shows one); quiet while every front probes or waits.
    fn intel(&self) -> Intel {
        self.efforts
            .iter()
            .find_map(|e| match e {
                Effort::Striking(p) if p.staging().is_some() => Some(p.intel()),
                _ => None,
            })
            .unwrap_or(Intel::Quiet)
    }
}

/// An effort's ground: the sectors its side holds where its squads stand. Empty when none
/// stands on its own ground (all of them out probing): then any of the side's sectors.
fn ground(view: &CommanderView<'_>, squads: &[OwnSquad]) -> Vec<SectorId> {
    let me = view.side();
    let mut out: Vec<SectorId> = squads
        .iter()
        .map(|s| view.sector_at(s.centroid))
        .filter(|&s| view.sector(s).holder == me)
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Whether `sector` borders `ground` (any sector when `ground` is empty).
fn borders(view: &CommanderView<'_>, sector: SectorId, ground: &[SectorId]) -> bool {
    ground.is_empty()
        || view.borders().iter().any(|b| {
            (b.a == sector && ground.contains(&b.b)) || (b.b == sector && ground.contains(&b.a))
        })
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
