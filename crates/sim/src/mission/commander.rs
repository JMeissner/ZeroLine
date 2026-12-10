//! Who commands the attacker (plan M8, Decision 1; plan M17): nobody (each wave group
//! carries its own order), or the enemy commander playing the mission's doctrines, phase
//! by phase. A phase names one doctrine, or a pool the commander picks from by situation;
//! it lasts until its condition holds (the last one, to the end).

use crate::core::clock::Duration;
use crate::core::ids::{DoctrineId, SectorId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommanderKind {
    Scripted,
    /// At least one phase.
    Commanded(Vec<DoctrinePhase>),
}

/// One phase of the commander's plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoctrinePhase {
    /// One doctrine, or a pool (in the mission's order).
    pub doctrines: Vec<DoctrineId>,
    /// In a pool: how many of a doctrine's pushes end before the commander picks again.
    pub stint: u32,
    pub until: Until,
}

/// When a phase ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Until {
    /// The last phase: never.
    End,
    /// When `n` waves have arrived.
    Wave(u16),
    /// This long into the assault.
    Time(Duration),
    /// When the attacker holds the sector.
    Taken(SectorId),
    /// When this many of the commander's pushes were spent.
    Setbacks(u32),
}

impl CommanderKind {
    /// The commander of a single doctrine, for the whole battle.
    pub fn doctrine(id: DoctrineId) -> CommanderKind {
        CommanderKind::Commanded(vec![DoctrinePhase {
            doctrines: vec![id],
            stint: 1,
            until: Until::End,
        }])
    }

    /// Every doctrine the commander may play, in the order the phases name them, once each.
    pub fn doctrines(&self) -> Vec<DoctrineId> {
        let mut out = Vec::new();
        if let CommanderKind::Commanded(phases) = self {
            for d in phases.iter().flat_map(|p| &p.doctrines) {
                if !out.contains(d) {
                    out.push(*d);
                }
            }
        }
        out
    }
}
