//! What one of the commander's efforts is doing (plan M17): an effort is an axis of a
//! massed attack, or a front's squads. Its method (`ai::method`) moves it from state to
//! state; every method's main effort is a push (`ai::push`).

use crate::ai::Intel;
use crate::ai::push::Push;
use crate::core::clock::Tick;
use crate::core::ids::SectorId;
use crate::core::math::Vec2;
use crate::forces::SquadRef;

#[derive(Clone, Debug, PartialEq)]
pub enum Effort {
    /// No squads yet, or nothing to attack.
    Waiting,
    /// Probes go in; everyone else assembles at `assembly` (*Recon in force*).
    Probing {
        since: Tick,
        assembly: Vec2,
        probes: Vec<Probe>,
    },
    /// A push gathers or goes in.
    Pushing(Push),
    /// `squads` keep `target` under fire from a firing line at `line`, never going in
    /// (*Hammer and anvil*'s anvil).
    Fixing {
        target: SectorId,
        line: Vec2,
        since: Tick,
        squads: Vec<SquadRef>,
    },
    /// Vehicles (`squads`) race past the push's target to `target` (*Armored thrust*).
    Thrusting {
        target: SectorId,
        since: Tick,
        squads: Vec<SquadRef>,
    },
}

/// One probe: a few squads sent at one candidate.
#[derive(Clone, Debug, PartialEq)]
pub struct Probe {
    pub target: SectorId,
    pub squads: Vec<SquadRef>,
    /// Soldiers sent in.
    pub launched: u32,
}

impl Effort {
    /// Its push, if it's pushing.
    pub fn push(&self) -> Option<Push> {
        match self {
            Effort::Pushing(p) => Some(*p),
            Effort::Waiting
            | Effort::Probing { .. }
            | Effort::Fixing { .. }
            | Effort::Thrusting { .. } => None,
        }
    }

    /// The squads it holds by name (a probe's, an anvil's, a thrust's): none for a push,
    /// whose squads are dealt to it every decision.
    pub fn squads(&self) -> Vec<crate::forces::SquadRef> {
        match self {
            Effort::Waiting | Effort::Pushing(_) => Vec::new(),
            Effort::Probing { probes, .. } => probes
                .iter()
                .flat_map(|p| p.squads.iter().copied())
                .collect(),
            Effort::Fixing { squads, .. } | Effort::Thrusting { squads, .. } => squads.clone(),
        }
    }

    /// The sectors it's going at: its probes' targets, or its push's.
    pub fn targets(&self) -> Vec<SectorId> {
        match self {
            Effort::Waiting => Vec::new(),
            Effort::Probing { probes, .. } => probes.iter().map(|p| p.target).collect(),
            Effort::Pushing(p) => vec![p.target()],
            Effort::Fixing { target, .. } | Effort::Thrusting { target, .. } => vec![*target],
        }
    }

    /// What the defender knows of it (the snapshot's intel): only a push shows.
    pub fn intel(&self) -> Option<Intel> {
        self.push().map(Push::intel)
    }
}
