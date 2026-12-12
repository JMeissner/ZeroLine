//! The enemy commander: the strategic layer (plan M8, design-research §B.5, architecture
//! §4.7). `decide` is the only writer of `World.commander`.
//!
//! A commander plays a `Doctrine`. Every `period` of the assault it gets a
//! `CommanderView` (its side's fog, nothing more), decides, and answers with `Command`s,
//! which `orders` applies as its side's, exactly like the player's, and with reports: the
//! radio chatter the defender hears (`PresentationEvent::Intel`). The doctrine's `intel` is
//! the current state of its plan as the defender knows it (the snapshot's intel).
//!
//! The commander has its own rng stream, so a decision drawing a number doesn't shift the
//! combat rolls after it.

mod call_in;
mod commanded;
mod effort;
mod escort;
mod fit;
mod ledger;
mod method;
mod picture;
mod plan;
mod push;
#[cfg(test)]
mod scenario;
pub mod scoring;
mod threat;
mod view;

pub use commanded::{Commanded, Course, Route};
pub use effort::{Effort, Infiltration, Leg, Mark, MarkKind, Probe};
pub use fit::{Situation, Why};
pub use ledger::{Held, Ledger, Loss, Struck};
pub use picture::Role;
pub use picture::{Fate, Known, KnownAa, KnownBuilding, Picture, Sighting};
pub use plan::Plan;
pub use push::{Over, Push, Resolve};
pub use view::{
    CommanderView, NextWave, OwnAbility, OwnSquad, OwnZone, SectorState, SeenSoldier, Sources,
    StruckBy,
};

use serde::Serialize;

use crate::abilities::Abilities;
use crate::combat::Combat;
use crate::content::{Content, Method};
use crate::core::clock::Tick;
use crate::core::events::EventQueue;
use crate::core::ids::{DoctrineId, SectorId};
use crate::core::math::Vec2;
use crate::core::rng::Rng;
use crate::economy::Economy;
use crate::forces::{Forces, Rosters};
use crate::map::Map;
use crate::mission::{CommanderKind, Mission, Phase, Waves};
use crate::orders::Command;
use crate::output::PresentationEvent;
use crate::territory::Territory;
use crate::vision::Vision;
use crate::zones::Zones;

/// The commander's rng stream: independent of the simulation's for the same seed.
const AI_STREAM: u64 = 0x0041_4943_4d44; // "AICMD"

/// A way of commanding an attack: a doctrine from `doctrines.json` (`Commanded`), or the
/// tests' fixed command list (`Scripted` aside).
pub trait Doctrine {
    /// Called every `period` with what its side knows. Returns commands through `out`, and
    /// reports what the enemy is allowed to learn.
    fn decide(&mut self, view: &CommanderView<'_>, rng: &mut Rng, out: &mut Decision);
    /// What the defender knows of the current plan (the snapshot's intel).
    fn intel(&self) -> Intel;
}

/// What one decision produced.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Decision {
    pub commands: Vec<Command>,
    pub reports: Vec<Report>,
    /// The pushes that ended in it, for the commander's own count (never reported).
    pub ends: Vec<Over>,
}

/// A radio report: what the defender learns of the commander's plan. Always true.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum Report {
    /// A probe goes at `sector` (*Recon in force*).
    Probing { sector: SectorId },
    /// A gathering starts at `at`, opposite `sector`; `armor`: with vehicles.
    Massing {
        sector: SectorId,
        at: Vec2,
        armor: bool,
    },
    /// The push goes in.
    Attacking { sector: SectorId },
    /// The reserve follows it.
    ReserveCommitted { sector: SectorId },
    /// The push on `sector` is spent.
    Regrouping { sector: SectorId },
    /// It leaves `sector` alone for what it cost it (`learns`).
    Avoiding { sector: SectorId },
    /// The gathering opposite `from` moves to `to`: `from` was reinforced in sight (`adapts`).
    Shifting { from: SectorId, to: SectorId },
    /// A sector fell fast: it pushes straight on through toward `sector` (`adapts`).
    Exploiting { sector: SectorId },
    /// A group keeps `sector` under fire from its edge, without going in (*Hammer and
    /// anvil*'s anvil).
    Fixing { sector: SectorId },
    /// The next wave comes in at map entry `entry` (one of those the mission lets it): the
    /// commander chose it.
    Column { entry: u16 },
    /// Vehicles race past the push's target toward `sector`, behind it (*Armored thrust*).
    Bypassing { sector: SectorId },
    /// The push moves up to a firing line and shells `sector` before it goes in (*Siege*).
    Sieging { sector: SectorId },
    /// A small group slips through `through` (the sector it passes, never its goal)
    /// (*Infiltrator*).
    Infiltrating { through: SectorId },
    /// The commander changes doctrine (plan M17): what it plays now, how it attacks, and
    /// why it picked it.
    Changing {
        doctrine: DoctrineId,
        tactic: Tactic,
        why: Why,
    },
}

/// How a doctrine attacks, as the radio may tell it: its method's kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum Tactic {
    Mass,
    Probe,
    Broad,
    PinAndFlank,
    Bypass,
    Feint,
    Siege,
    Infiltrate,
}

impl Tactic {
    pub fn of(method: Method) -> Tactic {
        match method {
            Method::Mass { .. } => Tactic::Mass,
            Method::Probe(_) => Tactic::Probe,
            Method::Broad { .. } => Tactic::Broad,
            Method::PinAndFlank { .. } => Tactic::PinAndFlank,
            Method::Bypass => Tactic::Bypass,
            Method::Feint { .. } => Tactic::Feint,
            Method::Siege { .. } => Tactic::Siege,
            Method::Infiltrate { .. } => Tactic::Infiltrate,
        }
    }
}

/// Whether the reserve of a push has gone in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reserve {
    Held,
    Committed,
}

/// What the defender knows of the commander's plan right now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Intel {
    Quiet,
    Massing {
        sector: SectorId,
        at: Vec2,
        armor: bool,
    },
    Attacking {
        sector: SectorId,
        from: Vec2,
        reserve: Reserve,
    },
}

/// The commander the world keeps.
#[derive(Clone, Debug)]
pub enum Commander {
    /// The mission's waves carry their own orders; no decisions, no intel.
    Scripted,
    Commanded {
        rng: Rng,
        doctrine: Box<Commanded>,
    },
}

impl Commander {
    /// The commander the mission names.
    pub fn new(mission: &Mission, content: &Content, map: &Map, seed: u64) -> Commander {
        match &mission.commander {
            CommanderKind::Scripted => Commander::Scripted,
            CommanderKind::Commanded(phases) => Commander::Commanded {
                rng: Rng::new(seed, AI_STREAM),
                doctrine: Box::new(Commanded::new(
                    phases.clone(),
                    content,
                    1 + mission.fronts.len(),
                    map.sectors.len(),
                )),
            },
        }
    }

    /// How it attacks now and why (`None`: scripted, not started yet, or changing).
    pub fn playing(&self) -> Option<(Tactic, Why)> {
        match self {
            Commander::Commanded { doctrine, .. } => match doctrine.course() {
                Course::Playing { why, .. } => Some((Tactic::of(doctrine.tuning().method), why)),
                Course::Starting | Course::Changing { .. } => None,
            },
            Commander::Scripted => None,
        }
    }

    pub fn intel(&self) -> Intel {
        match self {
            Commander::Scripted => Intel::Quiet,
            Commander::Commanded { doctrine, .. } => doctrine.intel(),
        }
    }

    /// The entry it chose for wave `waves`'s next arrival, if it chose one.
    pub fn route(&self, waves: Waves) -> Option<usize> {
        match (self, waves) {
            (Commander::Commanded { doctrine, .. }, Waves::Coming { next, .. }) => {
                doctrine.route_for(next)
            }
            _ => None,
        }
    }

    /// Every mark of its plan on the defender's map, effort by effort (plan M17).
    pub fn marks(&self) -> Vec<Mark> {
        match self {
            Commander::Scripted => Vec::new(),
            Commander::Commanded { doctrine, .. } => {
                doctrine.efforts().iter().flat_map(Effort::marks).collect()
            }
        }
    }
}

/// What `decide` reads: last tick's world.
pub struct Reads<'a> {
    pub forces: &'a Forces,
    pub combat: &'a Combat,
    pub rosters: &'a Rosters,
    pub zones: &'a Zones,
    pub vision: &'a Vision,
    pub territory: &'a Territory,
    pub map: &'a Map,
    pub mission: &'a Mission,
    pub content: &'a Content,
    pub economy: &'a Economy,
    pub abilities: &'a Abilities,
    pub phase: Phase,
    pub waves: Waves,
    pub clock: Tick,
}

impl<'a> Reads<'a> {
    /// The view of the side the commander commands: the one the player doesn't.
    pub fn view(&self) -> CommanderView<'a> {
        CommanderView::new(Sources {
            side: self.mission.player.other(),
            forces: self.forces,
            combat: self.combat,
            rosters: self.rosters,
            zones: self.zones,
            vision: self.vision,
            territory: self.territory,
            map: self.map,
            mission: self.mission,
            content: self.content,
            economy: self.economy,
            abilities: self.abilities,
            phase: self.phase,
            waves: self.waves,
            clock: self.clock,
        })
    }
}

/// Every `period` of the assault (on ticks where `clock % period == 0`), lets the commander
/// decide: pushes its commands into `commands` (for `orders`, as its side's) and its reports
/// as `Intel` events.
pub fn decide(
    commander: &mut Commander,
    r: &Reads<'_>,
    commands: &mut EventQueue<Command>,
    out: &mut EventQueue<PresentationEvent>,
) {
    let Phase::Assault { .. } = r.phase else {
        return;
    };
    match commander {
        Commander::Scripted => {}
        Commander::Commanded { rng, doctrine } => {
            if r.clock.0.is_multiple_of(doctrine.period().0.max(1)) {
                run(doctrine.as_mut(), rng, &r.view(), commands, out);
            }
        }
    }
}

/// One decision of `doctrine`.
pub fn run<D: Doctrine>(
    doctrine: &mut D,
    rng: &mut Rng,
    view: &CommanderView<'_>,
    commands: &mut EventQueue<Command>,
    out: &mut EventQueue<PresentationEvent>,
) {
    let mut decision = Decision::default();
    doctrine.decide(view, rng, &mut decision);
    for c in decision.commands {
        commands.push(c);
    }
    for report in decision.reports {
        out.push(PresentationEvent::Intel { report });
    }
}

/// The scores of every candidate target as the commander would weigh them now (the AI
/// debug channel: `harness battle --explain`). Empty for a scripted attack.
pub fn explain(commander: &Commander, r: &Reads<'_>) -> Vec<scoring::Scores> {
    match commander {
        Commander::Scripted => Vec::new(),
        Commander::Commanded { doctrine, .. } => doctrine.explain(&r.view()),
    }
}

#[cfg(test)]
mod tests;
