//! The economy: the prep budget. Spent and refunded only through `spend` and `refund`, by
//! `orders`. (M9 adds command points: a different resource, not this budget.)

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Economy {
    budget: u32,
}

impl Economy {
    pub fn new(budget: u32) -> Economy {
        Economy { budget }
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spending_and_refunding_keep_the_budget_exact() {
        let mut e = Economy::new(200);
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
}
