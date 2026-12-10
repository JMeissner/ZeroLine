//! The ledger: what the commander has suffered (plan M17). It's fog-fair by construction:
//! its own squads' soldiers (it counts its own dead), and the enemy's strikes that landed on
//! its soldiers. Updated each decision; the commander's state (hashed). What a doctrine
//! learns from it: which sectors cost it most (`learns`), and when the enemy's guns last
//! fired on it (the Cooldown hunter: cooldowns are public).

use crate::ai::view::CommanderView;
use crate::core::clock::Tick;
use crate::core::ids::{AbilityDefId, SectorId};
use crate::core::math::Vec2;
use crate::forces::SquadRef;

/// One of its squads as the last decision saw it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    pub squad: SquadRef,
    pub soldiers: u32,
    pub sector: SectorId,
}

/// Its soldiers lost in one sector.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Loss {
    pub soldiers: u32,
    /// When it last lost one there.
    pub at: Tick,
}

/// The last enemy strike of one ability that landed on its soldiers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Struck {
    pub at: Vec2,
    pub sector: SectorId,
    pub cast: Tick,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ledger {
    /// Its squads at the last decision, by squad (index, then version).
    held: Vec<Held>,
    /// Per sector.
    lost: Vec<Loss>,
    /// Per ability in content order (`None`: it never felt one).
    struck: Vec<Option<Struck>>,
}

impl Ledger {
    /// Nothing suffered yet, on a map of `sectors` sectors, with `abilities` abilities in the
    /// content.
    pub fn new(sectors: usize, abilities: usize) -> Ledger {
        Ledger {
            held: Vec::new(),
            lost: vec![Loss::default(); sectors],
            struck: vec![None; abilities],
        }
    }

    /// Counts the soldiers each of its squads lost since the last decision, where it
    /// stands now (or stood last, if it's gone), and the strikes landing on it now.
    pub fn update(&mut self, view: &CommanderView<'_>) {
        let now = view.clock();
        let mut held: Vec<Held> = view
            .own_squads()
            .map(|s| Held {
                squad: s.squad,
                soldiers: s.soldiers,
                sector: view.sector_at(s.centroid),
            })
            .collect();
        held.sort_by_key(|h| (h.squad.index, h.squad.version));
        for before in &self.held {
            let (left, sector) = match held
                .binary_search_by_key(&(before.squad.index, before.squad.version), |h| {
                    (h.squad.index, h.squad.version)
                }) {
                Ok(i) => (held[i].soldiers, held[i].sector),
                Err(_) => (0, before.sector),
            };
            let fell = before.soldiers.saturating_sub(left);
            if fell > 0 {
                let loss = &mut self.lost[sector.index()];
                loss.soldiers = loss.soldiers.saturating_add(fell);
                loss.at = now;
            }
        }
        self.held = held;
        for s in view.strikes_on_me() {
            let slot = &mut self.struck[s.ability.index()];
            if slot.is_none_or(|last| last.cast.0 <= s.cast.0) {
                *slot = Some(Struck {
                    at: s.at,
                    sector: view.sector_at(s.at),
                    cast: s.cast,
                });
            }
        }
    }

    /// Whether a strike of the enemy's landed on its soldiers within `within` before `now`.
    pub fn shelled(&self, now: Tick, within: crate::core::clock::Duration) -> bool {
        self.struck
            .iter()
            .flatten()
            .any(|s| now.0.saturating_sub(s.cast.0) <= within.0)
    }

    /// Its soldiers lost in `sector` so far.
    pub fn lost(&self, sector: SectorId) -> u32 {
        self.lost[sector.index()].soldiers
    }

    /// The last strike of the enemy's `ability` that landed on its soldiers.
    pub fn struck(&self, ability: AbilityDefId) -> Option<Struck> {
        self.struck[ability.index()]
    }

    /// Every ability's last strike on it, in content order.
    pub fn strikes(&self) -> impl Iterator<Item = (AbilityDefId, Struck)> + '_ {
        self.struck
            .iter()
            .enumerate()
            .filter_map(|(i, s)| Some((AbilityDefId(u16::try_from(i).ok()?), (*s)?)))
    }

    /// For the hash: its squads, then its losses per sector.
    pub fn held(&self) -> &[Held] {
        &self.held
    }

    pub fn losses(&self) -> &[Loss] {
        &self.lost
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forces::{Side, SquadOrder};
    use crate::testing::{TestWorld, at, commander_reads, refresh};

    #[test]
    fn it_counts_its_dead_where_they_fell_and_nothing_else() {
        let soldiers: Vec<_> = [0.0, 2.0, 4.0, 6.0, 8.0]
            .map(|x| at(20.0 + x, 20.0))
            .to_vec();
        let mut w = TestWorld::shipped()
            .squad("rifle_squad", Side::Attacker, SquadOrder::Hold, &soldiers)
            .build();
        let mut ledger = Ledger::new(w.map.sectors.len(), w.content.abilities().count());
        ledger.update(&commander_reads(&w).view());
        assert_eq!(ledger.lost(SectorId(0)), 0);
        // Three of its soldiers fall.
        let id = w.forces.squads.iter().next().map(|(id, _)| id).unwrap();
        let fallen: Vec<_> = w.rosters.get(id).unwrap().members[..3].to_vec();
        for a in fallen {
            w.forces.agents.remove(a);
        }
        refresh(&mut w);
        ledger.update(&commander_reads(&w).view());
        assert_eq!(ledger.lost(SectorId(0)), 3);
        // Nothing new: nothing more.
        ledger.update(&commander_reads(&w).view());
        assert_eq!(ledger.lost(SectorId(0)), 3);
        assert_eq!(ledger.strikes().count(), 0);
    }
}
