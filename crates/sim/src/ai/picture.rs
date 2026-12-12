//! The picture: what the commander remembers seeing of the enemy, per sector (plan M8,
//! Decision 6), and of what kind (plan M17: by role). Updated each decision from the view,
//! so it holds only soldiers its side saw; a sighting older than the doctrine's `memory`
//! counts as nothing. It's the commander's state (hashed): what lets a doctrine react to the
//! defense it has seen, and only to that.

use crate::ai::view::CommanderView;
use crate::core::clock::{Duration, Tick};
use crate::core::ids::SectorId;
use crate::orders::Command;

mod known;

pub use known::{Fate, Known, KnownAa, KnownBuilding};

/// What a soldier is to the commander, from its unit's public facts (`CommanderView::role`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    /// Riflemen and the like.
    Infantry,
    /// A weapon that keeps a stretch of ground under fire (an MG, an HMG).
    Mg,
    /// A weapon that picks armor first (an AT team, an AT gun).
    AntiTank,
    /// An armored vehicle.
    Armor,
    /// A weapon that lobs its rounds from behind (a mortar, a rocket truck).
    Indirect,
}

impl Role {
    pub const ALL: [Role; 5] = [
        Role::Infantry,
        Role::Mg,
        Role::AntiTank,
        Role::Armor,
        Role::Indirect,
    ];

    pub fn index(self) -> usize {
        self as usize
    }
}

/// The last sighting in one sector.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sighting {
    /// Enemy soldiers seen there at once.
    pub soldiers: u16,
    /// Of them, per role (`Role::index`).
    pub roles: [u16; 5],
    pub at: Tick,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// Per sector.
    seen: Vec<Sighting>,
    /// The enemy's anti-air and buildings (plan M23).
    known: Known,
}

impl Picture {
    /// Nothing seen yet, on a map of `sectors` sectors.
    pub fn new(sectors: usize) -> Picture {
        Picture {
            seen: vec![Sighting::default(); sectors],
            known: Known::default(),
        }
    }

    /// Counts the enemy soldiers the view shows in each sector, by role; a sector with any
    /// replaces its sighting. A sector where none are seen keeps what was seen there before.
    pub fn update(&mut self, view: &CommanderView<'_>) {
        let mut counts = vec![Sighting::default(); self.seen.len()];
        for soldier in view.enemies() {
            let c = &mut counts[view.sector_at(soldier.pos).index()];
            c.soldiers = c.soldiers.saturating_add(1);
            let role = &mut c.roles[view.role(soldier.unit).index()];
            *role = role.saturating_add(1);
        }
        let now = view.clock();
        for (s, count) in self.seen.iter_mut().zip(counts) {
            if count.soldiers > 0 {
                *s = Sighting { at: now, ..count };
            }
        }
        self.known.update(view);
    }

    /// Notes what `commands` strike (`Known::strike`).
    pub fn strike(&mut self, view: &CommanderView<'_>, commands: &[Command]) {
        self.known.strike(view, commands);
    }

    /// What it knows of the enemy's anti-air and buildings.
    pub fn known(&self) -> &Known {
        &self.known
    }

    /// The enemy soldiers remembered in `sector` at `now`: the last sighting, unless it's
    /// older than `memory`.
    pub fn remembered(&self, sector: SectorId, now: Tick, memory: Duration) -> u16 {
        self.fresh(sector, now, memory).map_or(0, |s| s.soldiers)
    }

    /// Of them, those of `role`.
    pub fn remembered_role(
        &self,
        sector: SectorId,
        role: Role,
        now: Tick,
        memory: Duration,
    ) -> u16 {
        self.fresh(sector, now, memory)
            .map_or(0, |s| s.roles[role.index()])
    }

    /// When the commander last saw anyone in `sector` (`None`: never).
    pub fn last_seen(&self, sector: SectorId) -> Option<Tick> {
        let s = self.seen[sector.index()];
        (s.soldiers > 0).then_some(s.at)
    }

    /// The last sighting in `sector`, unless it's older than `memory` or empty.
    fn fresh(&self, sector: SectorId, now: Tick, memory: Duration) -> Option<Sighting> {
        let s = self.seen[sector.index()];
        (s.soldiers > 0 && now.0.saturating_sub(s.at.0) <= memory.0).then_some(s)
    }

    /// Every sector's last sighting, in sector order (for the hash).
    pub fn sightings(&self) -> &[Sighting] {
        &self.seen
    }
}
