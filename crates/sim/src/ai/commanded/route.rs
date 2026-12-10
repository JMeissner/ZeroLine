//! Which entry the commander's next wave comes in at (plan M17): of those the mission lets
//! it, picked shortly before the wave arrives, toward the target it likes best then.

use super::Commanded;
use crate::ai::scoring::{self, Weighing};
use crate::ai::view::CommanderView;
use crate::ai::{Decision, Report};
use crate::core::clock::{Duration, TICKS_PER_SECOND};

/// Where it sends its next wave, of the entries the mission lets it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// Nothing chosen yet.
    Open,
    Chosen {
        wave: u16,
        entry: usize,
    },
}

/// How long before a wave arrives the commander picks its entry (and reports it).
const ROUTE_LEAD: Duration = Duration(30 * TICKS_PER_SECOND);

impl Commanded {
    /// The entry it chose for wave `wave`.
    pub fn route_for(&self, wave: u16) -> Option<usize> {
        match self.route {
            Route::Chosen { wave: w, entry } if w == wave => Some(entry),
            Route::Chosen { .. } | Route::Open => None,
        }
    }

    /// Picks the next wave's entry `ROUTE_LEAD` before it arrives, once: of those the
    /// mission lets it, the one nearest the staging place of the target it likes best now
    /// (`Column`, when it's another entry than the last wave's).
    pub(super) fn pick_entry(&mut self, view: &CommanderView<'_>, out: &mut Decision) {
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
        let scores = scoring::score(view, weighing, None);
        let toward = scores
            .iter()
            .max_by(|a, b| a.total.total_cmp(&b.total).then(b.sector.cmp(&a.sector)))
            .and_then(|s| scoring::staging_place(view, s.sector));
        let entries: Vec<_> = view.entries().collect();
        let entry = (0..entries.len().min(64))
            .filter(|&e| next.choices & (1 << e) != 0)
            .min_by(|&a, &b| {
                let d = |e: usize| toward.map_or(0.0, |t| (entries[e] - t).length_squared());
                d(a).total_cmp(&d(b)).then(a.cmp(&b))
            });
        if let Some(entry) = entry {
            // The radio tells only of a column on another road than the last.
            let moved = match self.route {
                Route::Chosen { entry: last, .. } => last != entry,
                Route::Open => true,
            };
            self.route = Route::Chosen {
                wave: next.wave,
                entry,
            };
            if moved {
                out.reports.push(Report::Column {
                    entry: u16::try_from(entry).unwrap_or(u16::MAX),
                });
            }
        }
    }
}
