//! The picture: what the commander remembers seeing of the enemy, per sector (plan M8,
//! Decision 6). Updated each decision from the view, so it holds only soldiers its side
//! saw; a sighting older than the doctrine's `memory` counts as nothing. It's the
//! commander's state (hashed): what lets a doctrine react to the defense it has seen, and
//! only to that.

use crate::ai::view::CommanderView;
use crate::core::clock::{Duration, Tick};
use crate::core::ids::SectorId;

/// The last sighting in one sector.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sighting {
    /// Enemy soldiers seen there at once.
    pub soldiers: u16,
    pub at: Tick,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// Per sector.
    seen: Vec<Sighting>,
}

impl Picture {
    /// Nothing seen yet, on a map of `sectors` sectors.
    pub fn new(sectors: usize) -> Picture {
        Picture {
            seen: vec![Sighting::default(); sectors],
        }
    }

    /// Counts the enemy soldiers the view shows in each sector; a sector with any replaces
    /// its sighting. A sector where none are seen keeps what was seen there before.
    pub fn update(&mut self, view: &CommanderView<'_>) {
        let mut counts = vec![0u16; self.seen.len()];
        for soldier in view.enemies() {
            let c = &mut counts[view.sector_at(soldier.pos).index()];
            *c = c.saturating_add(1);
        }
        let now = view.clock();
        for (s, &count) in self.seen.iter_mut().zip(&counts) {
            if count > 0 {
                *s = Sighting {
                    soldiers: count,
                    at: now,
                };
            }
        }
    }

    /// The enemy soldiers remembered in `sector` at `now`: the last sighting, unless it's
    /// older than `memory`.
    pub fn remembered(&self, sector: SectorId, now: Tick, memory: Duration) -> u16 {
        let s = self.seen[sector.index()];
        if s.soldiers > 0 && now.0.saturating_sub(s.at.0) <= memory.0 {
            s.soldiers
        } else {
            0
        }
    }

    /// Every sector's last sighting, in sector order (for the hash).
    pub fn sightings(&self) -> &[Sighting] {
        &self.seen
    }
}
