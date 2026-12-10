//! The commanded doctrine (plan M17): the mission's doctrines, phase by phase, played by
//! their slots. It keeps one effort per axis (a massed attack) or per front (a probing
//! one), the picture of what its side has seen and the ledger of what it has suffered; the
//! doctrine's method moves the efforts.
//!
//! **Changing doctrine** happens only between pushes: when the phase moves on, or a pool's
//! best fit is another doctrine once the current one's `stint` of pushes has ended, the
//! commander lets every push run out (no new ones), and when every effort waits it starts
//! the new doctrine, reporting `Changing`. Gatherings it reported always launch, so every
//! `Massing` is still followed by `Attacking`.

use crate::ai::effort::Effort;
use crate::ai::fit::{Situation, Why};
use crate::ai::ledger::Ledger;
use crate::ai::method::{self, Ending};
use crate::ai::picture::Picture;
use crate::ai::plan::Plan;
use crate::ai::push::Over;
use crate::ai::scoring::{Scores, Weighing};
use crate::ai::view::CommanderView;
use crate::ai::{Decision, Doctrine, Intel, Report, Tactic};
use crate::content::{Content, DoctrineTuning};
use crate::core::clock::Duration;
use crate::core::ids::DoctrineId;
use crate::core::math::Scalar;
use crate::core::rng::Rng;
use crate::mission::DoctrinePhase;

/// Which doctrine it plays, and whether it's changing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Course {
    /// Before it has squads to command: nothing to pick for yet.
    Starting,
    /// Plays `doctrine` (an index into its doctrines); `pushes` of its pushes have ended
    /// since it was picked.
    Playing {
        doctrine: usize,
        why: Why,
        pushes: u32,
    },
    /// Lets `doctrine`'s pushes run out: no new ones, until every effort waits.
    Changing { doctrine: usize },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Commanded {
    /// Every doctrine its phases name, once each, in the order they're named.
    doctrines: Vec<(DoctrineId, DoctrineTuning)>,
    plan: Plan,
    course: Course,
    /// Per doctrine: a seeded nudge to its fit, drawn at each change in a pool, so close
    /// fits aren't decided by the list's order alone.
    jitter: Vec<Scalar>,
    /// The attack's fronts (at least the main one): a probing doctrine's efforts.
    fronts: usize,
    /// One per axis or front, in order (the main front first).
    efforts: Vec<Effort>,
    picture: Picture,
    ledger: Ledger,
    route: Route,
}

/// Where it sends its next wave, of the entries the mission lets it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// Nothing chosen (yet, or for a wave that has arrived).
    Open,
    Chosen {
        wave: u16,
        entry: usize,
    },
}

/// How long before a wave arrives the commander picks its entry (and reports it).
const ROUTE_LEAD: crate::core::clock::Duration =
    crate::core::clock::Duration(30 * crate::core::clock::TICKS_PER_SECOND);

impl Commanded {
    /// The commander of `phases` for an attack with `fronts` fronts (at least the main one),
    /// on a map of `sectors` sectors.
    pub fn new(
        phases: Vec<DoctrinePhase>,
        content: &Content,
        fronts: usize,
        sectors: usize,
    ) -> Commanded {
        let mut doctrines: Vec<(DoctrineId, DoctrineTuning)> = Vec::new();
        for &d in phases.iter().flat_map(|p| &p.doctrines) {
            if !doctrines.iter().any(|(id, _)| *id == d) {
                doctrines.push((d, content.doctrine(d).clone()));
            }
        }
        let count = doctrines.len();
        Commanded {
            doctrines,
            plan: Plan::new(phases),
            course: Course::Starting,
            jitter: vec![0.0; count],
            fronts: fronts.max(1),
            efforts: vec![Effort::Waiting],
            picture: Picture::new(sectors),
            ledger: Ledger::new(sectors, content.abilities().count()),
            route: Route::Open,
        }
    }

    /// How often it decides: its first doctrine's period (every doctrine of a mission
    /// decides as often as the first).
    pub fn period(&self) -> Duration {
        self.doctrines[0].1.period
    }

    /// The doctrine it plays (or lets run out), or its first before it starts.
    pub fn tuning(&self) -> &DoctrineTuning {
        &self.doctrines[self.playing()].1
    }

    pub fn course(&self) -> Course {
        self.course
    }

    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    pub fn jitter(&self) -> &[Scalar] {
        &self.jitter
    }

    /// Every effort, the first (the main front, the first axis) first.
    pub fn efforts(&self) -> &[Effort] {
        &self.efforts
    }

    /// The first effort.
    pub fn effort(&self) -> &Effort {
        &self.efforts[0]
    }

    pub fn picture(&self) -> &Picture {
        &self.picture
    }

    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    pub fn route(&self) -> Route {
        self.route
    }

    /// The entry it chose for wave `wave`.
    pub fn route_for(&self, wave: u16) -> Option<usize> {
        match self.route {
            Route::Chosen { wave: w, entry } if w == wave => Some(entry),
            Route::Chosen { .. } | Route::Open => None,
        }
    }

    /// Picks the next wave's entry `ROUTE_LEAD` before it arrives, once: of those the
    /// mission lets it, the one nearest the staging place of the target it likes best now
    /// (`Column`).
    fn pick_entry(&mut self, view: &CommanderView<'_>, out: &mut Decision) {
        let Some(next) = view.next_wave() else {
            return;
        };
        if self.route_for(next.wave).is_some() || next.in_ticks > ROUTE_LEAD.0 {
            return;
        }
        let tuning = &self.doctrines[self.playing()].1;
        let weighing = Weighing {
            picture: &self.picture,
            ledger: &self.ledger,
            targeting: tuning.target,
        };
        let scores = crate::ai::scoring::score(view, weighing, None);
        let toward = scores
            .iter()
            .max_by(|a, b| a.total.total_cmp(&b.total).then(b.sector.cmp(&a.sector)))
            .and_then(|s| crate::ai::scoring::staging_place(view, s.sector));
        let entries: Vec<_> = view.entries().collect();
        let entry = (0..entries.len().min(64))
            .filter(|&e| next.choices & (1 << e) != 0)
            .min_by(|&a, &b| {
                let d = |e: usize| toward.map_or(0.0, |t| (entries[e] - t).length_squared());
                d(a).total_cmp(&d(b)).then(a.cmp(&b))
            });
        if let Some(entry) = entry {
            self.route = Route::Chosen {
                wave: next.wave,
                entry,
            };
            out.reports.push(Report::Column {
                entry: u16::try_from(entry).unwrap_or(u16::MAX),
            });
        }
    }

    fn playing(&self) -> usize {
        match self.course {
            Course::Starting => 0,
            Course::Playing { doctrine, .. } | Course::Changing { doctrine } => doctrine,
        }
    }

    fn index_of(&self, id: DoctrineId) -> usize {
        self.doctrines
            .iter()
            .position(|(d, _)| *d == id)
            .unwrap_or(0)
    }

    /// The doctrine of the phase that suits the situation best, and why. One doctrine:
    /// the plan's. Equal fits: the one named first.
    fn pick(&self, view: &CommanderView<'_>) -> (usize, Why) {
        let phase = self.plan.phase();
        if let [only] = phase.doctrines[..] {
            return (self.index_of(only), Why::Plan);
        }
        let memory = self.tuning().target.memory;
        let situation = Situation::read(
            view,
            &self.picture,
            &self.ledger,
            memory,
            self.plan.setbacks(),
        );
        let playing = match self.course {
            Course::Playing { doctrine, .. } => Some(doctrine),
            Course::Starting | Course::Changing { .. } => None,
        };
        let mut best: Option<(Scalar, usize, Why)> = None;
        for &d in &phase.doctrines {
            let i = self.index_of(d);
            let (fit, why) = situation.fit(&self.doctrines[i].1.fit, playing == Some(i));
            let fit = fit + self.jitter[i];
            if best.is_none_or(|(b, _, _)| fit > b) {
                best = Some((fit, i, why));
            }
        }
        best.map_or((0, Why::Plan), |(_, i, why)| (i, why))
    }

    /// The course after this decision's look at the plan and the situation.
    fn steer(&mut self, view: &CommanderView<'_>, rng: &mut Rng, out: &mut Decision) {
        self.plan.advance(view);
        let (want, why) = self.pick(view);
        let phase_has =
            |s: &Commanded, i: usize| s.plan.phase().doctrines.contains(&s.doctrines[i].0);
        self.course = match self.course {
            Course::Starting if view.own_squads().next().is_none() => Course::Starting,
            Course::Starting => self.start(want, why, false, rng, out),
            Course::Playing {
                doctrine, pushes, ..
            } if doctrine != want
                && (pushes >= self.plan.phase().stint || !phase_has(self, doctrine)) =>
            {
                Course::Changing { doctrine }
            }
            Course::Changing { doctrine } if doctrine == want => Course::Playing {
                doctrine,
                why,
                pushes: 0,
            },
            Course::Changing { .. } if self.efforts.iter().all(|e| *e == Effort::Waiting) => {
                self.start(want, why, true, rng, out)
            }
            course => course,
        };
    }

    /// Starts playing doctrine `i`: its efforts, a new nudge for the pool, and (`report`)
    /// the radio's `Changing`.
    fn start(
        &mut self,
        i: usize,
        why: Why,
        report: bool,
        rng: &mut Rng,
        out: &mut Decision,
    ) -> Course {
        let (id, tuning) = &self.doctrines[i];
        let efforts = method::efforts(tuning.method, self.fronts);
        self.efforts = vec![Effort::Waiting; efforts.max(1)];
        if report {
            out.reports.push(Report::Changing {
                doctrine: *id,
                tactic: Tactic::of(tuning.method),
                why,
            });
        }
        // A pool's next pick gets a fresh nudge, within the doctrines' tie.
        if self.plan.phase().doctrines.len() > 1 {
            for (j, (_, t)) in self.doctrines.iter().enumerate() {
                let tie = t.target.tie;
                #[allow(clippy::cast_precision_loss)] // a draw below 1,000
                let unit = rng.below(1000) as Scalar / 1000.0;
                self.jitter[j] = tie * unit;
            }
        }
        Course::Playing {
            doctrine: i,
            why,
            pushes: 0,
        }
    }

    /// The scores of every candidate as the next decision would weigh them.
    pub fn explain(&self, view: &CommanderView<'_>) -> Vec<Scores> {
        let mut picture = self.picture.clone();
        picture.update(view);
        let mut ledger = self.ledger.clone();
        ledger.update(view);
        let tuning = self.tuning();
        let weighing = Weighing {
            picture: &picture,
            ledger: &ledger,
            targeting: tuning.target,
        };
        method::explain(tuning, weighing, &self.efforts, view)
    }
}

impl Doctrine for Commanded {
    fn decide(&mut self, view: &CommanderView<'_>, rng: &mut Rng, out: &mut Decision) {
        self.picture.update(view);
        self.ledger.update(view);
        self.steer(view, rng, out);
        self.pick_entry(view, out);
        let ending = match self.course {
            // Nobody to command yet.
            Course::Starting => return,
            Course::Playing { .. } => Ending::Continue,
            Course::Changing { .. } => Ending::WindDown,
        };
        let base = &self.doctrines[self.playing()].1;
        // A doctrine that learns spreads out after being shelled: wider staging zones.
        let spread = base.traits.learns.filter(|_| {
            self.ledger
                .shelled(view.clock(), crate::ai::fit::SHELLED_FOR)
        });
        let wider;
        let tuning = match spread {
            Some(l) => {
                wider = DoctrineTuning {
                    timing: crate::content::Timing {
                        staging_size: base.timing.staging_size * l.spread,
                        ..base.timing
                    },
                    ..base.clone()
                };
                &wider
            }
            None => base,
        };
        let weighing = Weighing {
            picture: &self.picture,
            ledger: &self.ledger,
            targeting: tuning.target,
        };
        method::decide(tuning, weighing, ending, &mut self.efforts, view, rng, out);
        for over in std::mem::take(&mut out.ends) {
            if let Over::Spent { .. } = over {
                self.plan.set_back();
            }
            if let Course::Playing { pushes, .. } = &mut self.course {
                *pushes = pushes.saturating_add(1);
            }
        }
    }

    /// The first push that's gathering or attacking (the snapshot shows one).
    fn intel(&self) -> Intel {
        self.efforts
            .iter()
            .find_map(Effort::intel)
            .unwrap_or(Intel::Quiet)
    }
}

#[cfg(test)]
mod tests;
