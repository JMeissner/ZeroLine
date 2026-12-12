//! Supplies (plan M24): what each side buys with. The player's prep budget *is* its stock:
//! prep draws on it with `pay` and `refund`, the assault with `spend`, and what's left when
//! the assault starts stays. `earn` pays each side for the enemies killed. `earned` and
//! `spent` count the assault's, for the ledger and the debrief.
//!
//! `orders` is the only one that pays, refunds, spends and notes what was bought; `earn` is
//! the only income.

use std::collections::BTreeMap;

use crate::content::Content;
use crate::core::clock::{Duration, Tick};
use crate::core::events::{Blast, Cause, EventQueue};
use crate::core::ids::UnitDefId;
use crate::core::math::Scalar;
use crate::forces::{PerSide, Side};
use crate::mission::Mission;
use crate::output::PresentationEvent;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Supplies {
    stock: PerSide<u32>,
    earned: PerSide<u32>,
    spent: PerSide<u32>,
    /// What bounties came to beyond whole points, 0–1: the next ones add to it.
    toward: PerSide<Scalar>,
    /// When each unit was last bought in the assault: how long it still cools down is derived.
    recruited: PerSide<BTreeMap<UnitDefId, Tick>>,
}

impl Supplies {
    /// Each side with `stock`.
    pub fn new(stock: PerSide<u32>) -> Supplies {
        Supplies {
            stock,
            ..Supplies::default()
        }
    }

    /// What `side` has left.
    pub fn stock(&self, side: Side) -> u32 {
        self.stock.get(side)
    }

    /// What `side`'s kills paid it.
    pub fn earned(&self, side: Side) -> u32 {
        self.earned.get(side)
    }

    /// What `side` spent in the assault.
    pub fn spent(&self, side: Side) -> u32 {
        self.spent.get(side)
    }

    /// How far `side`'s bounties are toward their next whole point, 0–1.
    pub fn toward(&self, side: Side) -> Scalar {
        self.toward.get(side)
    }

    /// Pays `cost` from the budget in prep, or fails, paying nothing, with how much it needs
    /// and how much is left.
    pub fn pay(&mut self, side: Side, cost: u32) -> Result<(), String> {
        self.take(side, cost, "budget")
    }

    /// Gives `cost` back (something sold back in prep).
    pub fn refund(&mut self, side: Side, cost: u32) {
        let stock = self.stock.of_mut(side);
        *stock = stock.saturating_add(cost);
    }

    /// Spends `cost` in the assault, or fails, spending nothing.
    pub fn spend(&mut self, side: Side, cost: u32) -> Result<(), String> {
        self.take(side, cost, "Supplies")?;
        *self.spent.of_mut(side) += cost;
        Ok(())
    }

    fn take(&mut self, side: Side, cost: u32, what: &str) -> Result<(), String> {
        let stock = self.stock.of_mut(side);
        *stock = stock
            .checked_sub(cost)
            .ok_or_else(|| format!("Not enough {what}: needs {cost}, {stock} left"))?;
        Ok(())
    }

    /// `side` bought a squad of `unit` at `now`.
    pub fn note_recruit(&mut self, side: Side, unit: UnitDefId, now: Tick) {
        self.recruited.of_mut(side).insert(unit, now);
    }

    /// How long until `side` may buy `unit` again (0: now).
    pub fn cooling(&self, side: Side, unit: UnitDefId, content: &Content, now: Tick) -> Duration {
        let ready = self
            .recruited
            .of(side)
            .get(&unit)
            .map_or(Tick(0), |&at| at + content.unit(unit).recruit_cooldown);
        Duration(ready.0.saturating_sub(now.0))
    }

    /// When `side` last bought each unit, in unit order (for the state hash).
    pub fn recruits(&self, side: Side) -> impl Iterator<Item = (UnitDefId, Tick)> + '_ {
        self.recruited.of(side).iter().map(|(&u, &t)| (u, t))
    }

    /// Adds `bounty`, keeping the fraction for the next.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // positive, small
    fn add(&mut self, side: Side, bounty: Scalar) {
        let toward = self.toward.of_mut(side);
        *toward += bounty;
        let whole = toward.floor();
        *toward -= whole;
        let whole = whole as u32;
        let (stock, earned) = (self.stock.of_mut(side), self.earned.of_mut(side));
        *stock = stock.saturating_add(whole);
        *earned = earned.saturating_add(whole);
    }
}

/// What killing one soldier (or vehicle) of `unit` pays.
pub fn bounty(unit: UnitDefId, content: &Content, mission: &Mission) -> Scalar {
    content.unit(unit).value() * mission.supplies.bounty
}

/// Pays the other side for every soldier who died this tick (`Killed`, which also covers the
/// ones lost aboard a helicopter): the mission's share of what he's worth. One killed by his
/// own side's ability or shell pays nobody.
pub fn earn(
    supplies: &mut Supplies,
    events: &EventQueue<PresentationEvent>,
    content: &Content,
    mission: &Mission,
) {
    for event in events {
        if let PresentationEvent::Killed { unit, side, by, .. } = *event
            && !friendly_fire(by, side)
        {
            let pays = bounty(UnitDefId(unit), content, mission);
            supplies.add(side.other(), pays);
        }
    }
}

/// Whether a soldier of `side` fell to his own side's blast. A crash doesn't count: the
/// enemy brought that aircraft down.
pub fn friendly_fire(by: Cause, side: Side) -> bool {
    match by {
        Cause::Blast {
            from: Blast::Ability { side: thrown, .. } | Blast::Weapon { side: thrown, .. },
        } => thrown == side,
        Cause::Weapon { .. }
        | Cause::Blast {
            from: Blast::Mine { .. } | Blast::Demolition | Blast::Crash { .. },
        } => false,
    }
}

#[cfg(test)]
mod tests;
