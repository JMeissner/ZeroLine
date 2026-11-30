//! The economy: the prep budget, and each side's command points (plan M9, Decision 1).
//!
//! The budget is spent and refunded only through `spend` and `refund`, by `orders`. Command
//! points are a different resource: `accrue` is the only writer of the income (one point
//! every `every` of the assault, up to `max`), and `orders` spends them through
//! `spend_points`. Nothing accrues in prep.

use crate::core::clock::Duration;
use crate::core::math::Scalar;
use crate::forces::{PerSide, Side};
use crate::mission::{Mission, Phase};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Economy {
    budget: u32,
    command: PerSide<CommandPoints>,
}

/// One side's command points, and how far it is toward the next one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CommandPoints {
    pub points: u32,
    pub toward: Duration,
}

impl Economy {
    /// The mission's budget, and each side at its starting points.
    pub fn new(budget: u32, mission: &Mission) -> Economy {
        let start = |side: Side| CommandPoints {
            points: mission.abilities.of(side).points.start,
            toward: Duration(0),
        };
        Economy {
            budget,
            command: PerSide {
                defender: start(Side::Defender),
                attacker: start(Side::Attacker),
            },
        }
    }

    /// What's left to spend.
    pub fn budget(&self) -> u32 {
        self.budget
    }

    /// Pays `cost`, or fails, spending nothing, with how much it needs and how much is left.
    pub fn spend(&mut self, cost: u32) -> Result<(), String> {
        let left = self
            .budget
            .checked_sub(cost)
            .ok_or_else(|| format!("Not enough budget: needs {cost}, {} left", self.budget))?;
        self.budget = left;
        Ok(())
    }

    /// Gives `cost` back (something sold back in prep).
    pub fn refund(&mut self, cost: u32) {
        self.budget = self.budget.saturating_add(cost);
    }

    /// `side`'s command points.
    pub fn points(&self, side: Side) -> u32 {
        self.command.get(side).points
    }

    /// `side`'s command points and progress, as stored (for the state hash).
    pub fn command(&self, side: Side) -> CommandPoints {
        self.command.get(side)
    }

    /// How far `side` is toward its next point, 0–1 (0 at the cap or without an income).
    #[allow(clippy::cast_precision_loss)] // intervals are at most 12,000 ticks
    pub fn progress(&self, side: Side, mission: &Mission) -> Scalar {
        let every = mission.abilities.of(side).points.every.0;
        if every == 0 {
            return 0.0;
        }
        self.command.get(side).toward.0 as Scalar / every as Scalar
    }

    /// Pays `cost` command points, or fails, spending nothing.
    pub fn spend_points(&mut self, side: Side, cost: u32) -> Result<(), String> {
        let c = self.command.of_mut(side);
        c.points = c
            .points
            .checked_sub(cost)
            .ok_or_else(|| format!("Not enough command points: needs {cost}, {} left", c.points))?;
        Ok(())
    }
}

/// In the assault, each side's progress grows by one tick; at `every` it's a point, until
/// `max`, where the progress stays 0.
pub fn accrue(economy: &mut Economy, mission: &Mission, phase: Phase) {
    let Phase::Assault { .. } = phase else {
        return;
    };
    for side in Side::BOTH {
        let rules = mission.abilities.of(side).points;
        let c = economy.command.of_mut(side);
        if c.points >= rules.max {
            c.toward = Duration(0);
            continue;
        }
        c.toward.0 += 1;
        if c.toward >= rules.every {
            c.points += 1;
            c.toward = Duration(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::clock::Tick;
    use crate::testing::{TestWorld, rect};

    const ASSAULT: Phase = Phase::Assault { since: Tick(0) };

    #[test]
    fn spending_and_refunding_keep_the_budget_exact() {
        let w = TestWorld::new().build();
        let mut e = Economy::new(200, &w.mission);
        assert_eq!(e.spend(120), Ok(()));
        assert_eq!(e.budget(), 80);
        assert_eq!(
            e.spend(120),
            Err("Not enough budget: needs 120, 80 left".into())
        );
        assert_eq!(e.budget(), 80);
        e.refund(120);
        assert_eq!(e.budget(), 200);
        assert_eq!(e.spend(200), Ok(()));
        assert_eq!(e.budget(), 0);
    }

    #[test]
    fn points_accrue_only_in_the_assault_one_per_every() {
        let w = TestWorld::new()
            .abilities(Side::Defender, &["artillery_barrage"], (3, 2.0, 10))
            .build();
        let mut e = Economy::new(0, &w.mission);
        assert_eq!(e.points(Side::Defender), 3);
        for _ in 0..100 {
            accrue(&mut e, &w.mission, Phase::Prep);
        }
        assert_eq!(e.points(Side::Defender), 3);
        for _ in 0..39 {
            accrue(&mut e, &w.mission, ASSAULT);
        }
        assert_eq!(e.points(Side::Defender), 3);
        assert!((e.progress(Side::Defender, &w.mission) - 39.0 / 40.0).abs() < 1e-6);
        accrue(&mut e, &w.mission, ASSAULT);
        assert_eq!(e.points(Side::Defender), 4);
        assert_eq!(e.progress(Side::Defender, &w.mission), 0.0);
    }

    #[test]
    fn points_stop_at_max_and_start_again_after_a_spend() {
        let w = TestWorld::new()
            .abilities(Side::Attacker, &["artillery_barrage"], (0, 1.0, 2))
            .build();
        let mut e = Economy::new(0, &w.mission);
        for _ in 0..200 {
            accrue(&mut e, &w.mission, ASSAULT);
        }
        assert_eq!(e.points(Side::Attacker), 2);
        assert_eq!(e.command(Side::Attacker).toward, Duration(0));
        assert_eq!(
            e.spend_points(Side::Attacker, 3),
            Err("Not enough command points: needs 3, 2 left".into())
        );
        assert_eq!(e.points(Side::Attacker), 2);
        assert_eq!(e.spend_points(Side::Attacker, 2), Ok(()));
        for _ in 0..20 {
            accrue(&mut e, &w.mission, ASSAULT);
        }
        assert_eq!(e.points(Side::Attacker), 1);
    }

    #[test]
    fn a_side_without_abilities_never_has_points() {
        let w = TestWorld::new()
            .prep(100, rect(0, 0, 5, 5))
            .abilities(Side::Defender, &["recon_drone"], (1, 1.0, 5))
            .build();
        let mut e = Economy::new(0, &w.mission);
        for _ in 0..500 {
            accrue(&mut e, &w.mission, ASSAULT);
        }
        assert_eq!(e.points(Side::Attacker), 0);
        assert_eq!(e.progress(Side::Attacker, &w.mission), 0.0);
        assert_eq!(e.points(Side::Defender), 5);
    }
}
