//! How a doctrine attacks (plan M17): each method moves the commander's efforts
//! (`ai::effort`) from state to state, with pushes (`ai::push`) as their main effort.
//!
//! - `mass`: massed pushes on one or more axes (*Steamroller*).
//! - `probe`: probes, then a strike where the line gave least (*Recon in force*).
//!
//! A new method is one module here, one `Method` variant and one `kind` in
//! `doctrines.json`.

use crate::ai::Decision;
use crate::ai::push::bombard;
use crate::ai::view::CommanderView;
use crate::content::DoctrineTuning;
use crate::core::ids::SectorId;

pub mod mass;
pub mod probe;

pub use mass::Mass;
pub use probe::Recon;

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
