//! What one of the commander's efforts is doing (plan M17): an effort is an axis of a
//! massed attack, a front's squads, or one part of a method's plan (an anvil, a thrust, a
//! decoy). Its method (`ai::method`) moves it from state to state; most methods' main
//! effort is a push (`ai::push`).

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
    /// (*Hammer and anvil*'s anvil, a *Feint*'s decoy once the real push is reported).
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
    /// A *Feint*'s decoy: `squads` gather openly as `push` (reported).
    Decoy { push: Push, squads: Vec<SquadRef> },
    /// Squads gather at `at` opposite `target` without a report yet (a *Feint*'s real push,
    /// while its decoy gathers).
    Assembling {
        target: SectorId,
        at: Vec2,
        since: Tick,
    },
    /// The push stands on a firing line at `line` and shells `target`, until what it sees
    /// there is down to its doctrine's `cracked` of the most it saw (*Siege*).
    Sieging {
        target: SectorId,
        line: Vec2,
        since: Tick,
        /// The most of the enemy it has remembered in the target since the siege began.
        seen: u16,
    },
    /// Small groups slip through cover toward sectors behind the line (*Infiltrator*).
    Infiltrating { groups: Vec<Infiltration> },
}

/// One probe: a few squads sent at one candidate.
#[derive(Clone, Debug, PartialEq)]
pub struct Probe {
    pub target: SectorId,
    pub squads: Vec<SquadRef>,
    /// Soldiers sent in.
    pub launched: u32,
}

/// One infiltrating group: through cover at `via` in `through`, then on to `target`.
#[derive(Clone, Debug, PartialEq)]
pub struct Infiltration {
    pub target: SectorId,
    pub through: SectorId,
    pub via: Vec2,
    pub squads: Vec<SquadRef>,
    pub leg: Leg,
}

/// Which leg of its way an infiltrating group is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leg {
    /// To its cover.
    Via,
    /// On to its target.
    Goal,
}

impl Effort {
    /// Its push, if it's pushing.
    pub fn push(&self) -> Option<Push> {
        match self {
            Effort::Pushing(p) => Some(*p),
            Effort::Waiting
            | Effort::Probing { .. }
            | Effort::Fixing { .. }
            | Effort::Thrusting { .. }
            | Effort::Decoy { .. }
            | Effort::Assembling { .. }
            | Effort::Sieging { .. }
            | Effort::Infiltrating { .. } => None,
        }
    }

    /// The squads it holds by name (a probe's, an anvil's, a thrust's, a decoy's, the
    /// infiltrators'): none for a push, whose squads are dealt to it every decision.
    pub fn squads(&self) -> Vec<SquadRef> {
        match self {
            Effort::Waiting
            | Effort::Pushing(_)
            | Effort::Assembling { .. }
            | Effort::Sieging { .. } => Vec::new(),
            Effort::Probing { probes, .. } => probes
                .iter()
                .flat_map(|p| p.squads.iter().copied())
                .collect(),
            Effort::Fixing { squads, .. }
            | Effort::Thrusting { squads, .. }
            | Effort::Decoy { squads, .. } => squads.clone(),
            Effort::Infiltrating { groups } => groups
                .iter()
                .flat_map(|g| g.squads.iter().copied())
                .collect(),
        }
    }

    /// The sectors it's going at: its probes' targets, or its push's.
    pub fn targets(&self) -> Vec<SectorId> {
        match self {
            Effort::Waiting => Vec::new(),
            Effort::Probing { probes, .. } => probes.iter().map(|p| p.target).collect(),
            Effort::Pushing(p) | Effort::Decoy { push: p, .. } => vec![p.target()],
            Effort::Fixing { target, .. }
            | Effort::Thrusting { target, .. }
            | Effort::Assembling { target, .. }
            | Effort::Sieging { target, .. } => vec![*target],
            Effort::Infiltrating { groups } => groups.iter().map(|g| g.target).collect(),
        }
    }

    /// What the defender knows of it (the snapshot's intel): a push, a decoy and a siege
    /// show (a siege as a massing at its firing line).
    pub fn intel(&self) -> Option<Intel> {
        match self {
            Effort::Pushing(p) | Effort::Decoy { push: p, .. } => Some(p.intel()),
            Effort::Sieging { target, line, .. } => Some(Intel::Massing {
                sector: *target,
                at: *line,
                armor: false,
            }),
            Effort::Waiting
            | Effort::Probing { .. }
            | Effort::Fixing { .. }
            | Effort::Thrusting { .. }
            | Effort::Assembling { .. }
            | Effort::Infiltrating { .. } => None,
        }
    }
}
