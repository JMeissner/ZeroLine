//! How a doctrine attacks (plan M17): each method moves the commander's efforts
//! (`ai::effort`) from state to state, with pushes (`ai::push`) as their main effort.
//!
//! - `mass`: massed pushes on one or more axes (*Steamroller*).
//! - `probe`: probes, then a strike where the line gave least (*Recon in force*).
//! - `broad`: a push on every sector at once, no reserve (*Broad front*).
//! - `anvil`: a push on the target while a group fixes its neighbour (*Hammer and anvil*).
//! - `bypass`: a push whose vehicles race past the target (*Armored thrust*).
//!
//! A new method is one module here, one `Method` variant and one `kind` in
//! `doctrines.json`.

use crate::ai::Decision;
use crate::ai::effort::Effort;
use crate::ai::push::{Push, bombard};
use crate::ai::scoring::{self, Scores, Weighing};
use crate::ai::view::CommanderView;
use crate::content::{DoctrineTuning, Method};
use crate::core::ids::SectorId;
use crate::core::rng::Rng;

pub mod anvil;
pub mod broad;
pub mod bypass;
pub mod mass;
pub mod probe;

pub use anvil::Pin;
pub use broad::Broad;
pub use bypass::Thrust;
pub use mass::Mass;
pub use probe::Recon;

/// How many efforts `method` starts with, for an attack with `fronts` fronts.
pub fn efforts(method: Method, fronts: usize) -> usize {
    match method {
        Method::Mass { axes } => axes,
        Method::Probe(_) => fronts,
        Method::Broad { .. } => 1,
        Method::PinAndFlank { .. } | Method::Bypass => 2,
    }
}

/// One decision of `tuning`'s method over `efforts`.
pub fn decide(
    tuning: &DoctrineTuning,
    weighing: Weighing<'_>,
    ending: Ending,
    efforts: &mut Vec<Effort>,
    view: &CommanderView<'_>,
    rng: &mut Rng,
    out: &mut Decision,
) {
    match tuning.method {
        Method::Mass { .. } => Mass {
            tuning,
            weighing,
            ending,
        }
        .decide(efforts, view, rng, out),
        Method::Probe(probing) => Recon {
            tuning,
            probing,
            weighing,
            ending,
        }
        .decide(efforts, view, rng, out),
        Method::Broad { most } => Broad {
            tuning,
            weighing,
            ending,
            most,
        }
        .decide(efforts, view, rng, out),
        Method::PinAndFlank { anvil } => Pin {
            tuning,
            weighing,
            ending,
            anvil,
        }
        .decide(efforts, view, rng, out),
        Method::Bypass => Thrust {
            tuning,
            weighing,
            ending,
        }
        .decide(efforts, view, rng, out),
    }
}

/// The scores of every candidate as `tuning`'s next decision would weigh them.
pub fn explain(
    tuning: &DoctrineTuning,
    weighing: Weighing<'_>,
    efforts: &[Effort],
    view: &CommanderView<'_>,
) -> Vec<Scores> {
    match tuning.method {
        Method::Mass { .. } => Mass {
            tuning,
            weighing,
            ending: Ending::Continue,
        }
        .explain(efforts, view),
        Method::Probe(probing) => Recon {
            tuning,
            probing,
            weighing,
            ending: Ending::Continue,
        }
        .explain(view),
        Method::Broad { .. } | Method::PinAndFlank { .. } | Method::Bypass => {
            let current = efforts.first().and_then(Effort::push).map(Push::target);
            scoring::score(view, weighing, current)
        }
    }
}

/// Whether a method starts new pushes (plan M17): it doesn't while the commander changes
/// doctrine, so its pushes run out and every effort comes to wait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Continue,
    WindDown,
}

/// One cast a decision at most: the doctrine's bombardment of the first of `targets` that
/// has something to shell.
pub(super) fn bombard_first(
    tuning: &DoctrineTuning,
    targets: &[SectorId],
    view: &CommanderView<'_>,
    out: &mut Decision,
) {
    if let Some(b) = tuning.support.bombard
        && let Some(cast) = targets
            .iter()
            .find_map(|&target| bombard::bombard(view, b, target))
    {
        out.commands.push(cast);
    }
}
