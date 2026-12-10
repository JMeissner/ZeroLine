//! Where the commander is in its mission's plan (plan M17): the phase it's in, moved on
//! when the phase's condition holds, and its setbacks (spent pushes) so far.

use crate::ai::view::CommanderView;
use crate::mission::{DoctrinePhase, Phase, Until, Waves};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    phases: Vec<DoctrinePhase>,
    /// The phase it's in.
    at: usize,
    /// Its pushes spent so far.
    setbacks: u32,
}

impl Plan {
    /// At the first of `phases` (at least one).
    pub fn new(phases: Vec<DoctrinePhase>) -> Plan {
        Plan {
            phases,
            at: 0,
            setbacks: 0,
        }
    }

    pub fn phase(&self) -> &DoctrinePhase {
        &self.phases[self.at]
    }

    /// The phase's index.
    pub fn at(&self) -> usize {
        self.at
    }

    pub fn setbacks(&self) -> u32 {
        self.setbacks
    }

    /// One more push spent.
    pub fn set_back(&mut self) {
        self.setbacks = self.setbacks.saturating_add(1);
    }

    /// Moves on past every phase whose condition holds now.
    pub fn advance(&mut self, view: &CommanderView<'_>) {
        while self.at + 1 < self.phases.len() && self.over(self.phases[self.at].until, view) {
            self.at += 1;
        }
    }

    fn over(&self, until: Until, view: &CommanderView<'_>) -> bool {
        match until {
            Until::End => false,
            Until::Wave(n) => match view.waves() {
                Waves::Coming { next, .. } => next >= n,
                Waves::Done => true,
            },
            Until::Time(t) => match view.phase() {
                Phase::Assault { since } => view.clock().0.saturating_sub(since.0) >= t.0,
                Phase::Prep | Phase::Resolved { .. } => false,
            },
            Until::Taken(sector) => view.sector(sector).holder == view.side(),
            Until::Setbacks(n) => self.setbacks >= n,
        }
    }

    /// Every phase, and the setbacks (for the hash).
    pub fn phases(&self) -> &[DoctrinePhase] {
        &self.phases
    }
}
