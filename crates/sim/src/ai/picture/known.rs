//! What the commander knows of the enemy's anti-air and of its buildings (plan M23): where
//! it saw them last. Part of the picture, so it holds only what its side saw: anti-air
//! shows itself by firing, like any gun (`vision::flash`).
//!
//! - **Anti-air** is remembered where it was seen last, until the commander sees that spot
//!   without it, or for the doctrine's `support.air.memory`.
//! - **A building** stays where it is, so it's remembered until the commander sees its spot
//!   without it, or until what it has thrown at it since would have destroyed it.

use crate::ai::view::{CommanderView, SeenAa, SeenBuilding};
use crate::core::clock::{Duration, Tick};
use crate::core::ids::{StructureDefId, UnitDefId};
use crate::core::math::{Scalar, Vec2};
use crate::orders::{Command, Order, Target};

/// Anti-air of the same unit seen this near where one was last seen is the same one, moved, m.
const SAME: Scalar = 60.0;
/// Buildings of one kind seen this near each other are the same one, m.
const SAME_SPOT: Scalar = 1.0;
/// A strike aimed this near a building is aimed at it, m.
const AIMED: Scalar = 5.0;

/// Anti-air where it was seen last.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KnownAa {
    pub unit: UnitDefId,
    pub at: Vec2,
    pub shooters: u16,
    pub seen: Tick,
}

/// A building it has seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KnownBuilding {
    pub def: StructureDefId,
    pub at: Vec2,
    pub fate: Fate,
}

/// What became of a building since it was seen standing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fate {
    /// It stood when last seen; `struck`: the damage thrown at it since, as far as the
    /// commander knows (it can't see what came of it).
    Standing { struck: Scalar },
    /// Its spot was seen without it.
    Gone,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Known {
    aa: Vec<KnownAa>,
    buildings: Vec<KnownBuilding>,
}

impl Known {
    /// Takes in what the view shows now.
    pub fn update(&mut self, view: &CommanderView<'_>) {
        // Those in sight now; of the rest, not one whose spot it sees without it: it moved
        // away, or it's dead.
        let mut rest = std::mem::take(&mut self.aa);
        for seen in view.enemy_aa() {
            rest = self.sight_aa(rest, seen, view.clock());
        }
        self.aa
            .extend(rest.into_iter().filter(|k| !view.sees(k.at)));
        let standing = view.enemy_buildings();
        for seen in &standing {
            self.sight_building(*seen);
        }
        for k in &mut self.buildings {
            if view.sees(k.at) && !standing.iter().any(|s| same_building(k, s)) {
                k.fate = Fate::Gone;
            }
        }
    }

    /// One of them seen now: the nearest of its unit among the `rest` (those not seen yet this
    /// time), if one was near there, is the same one. The rest without it.
    fn sight_aa(&mut self, mut rest: Vec<KnownAa>, seen: SeenAa, now: Tick) -> Vec<KnownAa> {
        self.aa.push(KnownAa {
            unit: seen.unit,
            at: seen.at,
            shooters: seen.shooters,
            seen: now,
        });
        let distance = |k: &KnownAa| (k.at - seen.at).length_squared();
        let same = (0..rest.len())
            .filter(|&i| rest[i].unit == seen.unit && distance(&rest[i]) <= SAME * SAME)
            .min_by(|&a, &b| distance(&rest[a]).total_cmp(&distance(&rest[b])));
        if let Some(i) = same {
            rest.remove(i);
        }
        rest
    }

    fn sight_building(&mut self, seen: SeenBuilding) {
        let fate = Fate::Standing { struck: 0.0 };
        match self.buildings.iter_mut().find(|k| same_building(k, &seen)) {
            Some(k) => k.fate = fate,
            None => self.buildings.push(KnownBuilding {
                def: seen.def,
                at: seen.at,
                fate,
            }),
        }
    }

    /// Counts the strikes among `commands` against the buildings they're aimed at.
    pub fn strike(&mut self, view: &CommanderView<'_>, commands: &[Command]) {
        for c in commands {
            let Order::UseAbility {
                ability,
                target: Target::Point { at: aim },
            } = c.order
            else {
                continue;
            };
            for k in &mut self.buildings {
                if let Fate::Standing { struck } = &mut k.fate
                    && (k.at - aim).length() <= AIMED
                {
                    *struck += view.structure_damage(ability);
                }
            }
        }
    }

    /// The anti-air seen within `memory` of `now`.
    pub fn fresh_aa(&self, now: Tick, memory: Duration) -> impl Iterator<Item = &KnownAa> {
        self.aa
            .iter()
            .filter(move |k| now.0.saturating_sub(k.seen.0) <= memory.0)
    }

    /// The buildings it takes to be standing: not seen gone, nor struck with as much as they
    /// withstand.
    pub fn standing<'k>(
        &'k self,
        view: &'k CommanderView<'_>,
    ) -> impl Iterator<Item = &'k KnownBuilding> {
        self.buildings.iter().filter(|k| match k.fate {
            Fate::Standing { struck } => struck < view.hp(k.def),
            Fate::Gone => false,
        })
    }

    /// Every entry, those seen last first (for the hash).
    pub fn aa(&self) -> &[KnownAa] {
        &self.aa
    }

    pub fn buildings(&self) -> &[KnownBuilding] {
        &self.buildings
    }

    #[cfg(test)]
    pub(crate) fn for_test(aa: Vec<KnownAa>, buildings: Vec<KnownBuilding>) -> Known {
        Known { aa, buildings }
    }
}

fn same_building(k: &KnownBuilding, seen: &SeenBuilding) -> bool {
    k.def == seen.def && (k.at - seen.at).length() <= SAME_SPOT
}

#[cfg(test)]
mod tests;
