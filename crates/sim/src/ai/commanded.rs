//! The commanded doctrine (plan M17): a doctrine from `doctrines.json`, played by its
//! slots. It keeps one effort per axis (a massed attack) or per front (a probing one), the
//! picture of what its side has seen and the ledger of what it has suffered; its method
//! moves the efforts.

use crate::ai::effort::Effort;
use crate::ai::ledger::Ledger;
use crate::ai::method::{Mass, Recon};
use crate::ai::picture::Picture;
use crate::ai::scoring::{Scores, Weighing};
use crate::ai::view::CommanderView;
use crate::ai::{Decision, Doctrine, Intel};
use crate::content::{DoctrineTuning, Method};
use crate::core::clock::Duration;
use crate::core::rng::Rng;

#[derive(Clone, Debug, PartialEq)]
pub struct Commanded {
    tuning: DoctrineTuning,
    /// One per axis or front, in order (the main front first).
    efforts: Vec<Effort>,
    picture: Picture,
    ledger: Ledger,
}

impl Commanded {
    /// `tuning` for an attack with `fronts` fronts (at least the main one), on a map of
    /// `sectors` sectors, with `abilities` abilities in the content.
    pub fn new(
        tuning: DoctrineTuning,
        fronts: usize,
        sectors: usize,
        abilities: usize,
    ) -> Commanded {
        let efforts = match tuning.method {
            Method::Mass { axes } => axes,
            Method::Probe(_) => fronts,
        };
        Commanded {
            tuning,
            efforts: vec![Effort::Waiting; efforts.max(1)],
            picture: Picture::new(sectors),
            ledger: Ledger::new(sectors, abilities),
        }
    }

    pub fn period(&self) -> Duration {
        self.tuning.period
    }

    pub fn tuning(&self) -> &DoctrineTuning {
        &self.tuning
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

    /// The scores of every candidate as the next decision would weigh them.
    pub fn explain(&self, view: &CommanderView<'_>) -> Vec<Scores> {
        let mut picture = self.picture.clone();
        picture.update(view);
        let mut ledger = self.ledger.clone();
        ledger.update(view);
        let tuning = &self.tuning;
        let weighing = Weighing {
            picture: &picture,
            ledger: &ledger,
            targeting: tuning.target,
        };
        match tuning.method {
            Method::Mass { .. } => Mass { tuning, weighing }.explain(&self.efforts, view),
            Method::Probe(probing) => Recon {
                tuning,
                probing,
                weighing,
            }
            .explain(view),
        }
    }
}

impl Doctrine for Commanded {
    fn decide(&mut self, view: &CommanderView<'_>, rng: &mut Rng, out: &mut Decision) {
        self.picture.update(view);
        self.ledger.update(view);
        let tuning = &self.tuning;
        let weighing = Weighing {
            picture: &self.picture,
            ledger: &self.ledger,
            targeting: tuning.target,
        };
        match tuning.method {
            Method::Mass { .. } => {
                Mass { tuning, weighing }.decide(&mut self.efforts, view, rng, out);
            }
            Method::Probe(probing) => {
                Recon {
                    tuning,
                    probing,
                    weighing,
                }
                .decide(&mut self.efforts, view, rng, out);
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
