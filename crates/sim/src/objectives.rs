//! Objectives: the mission's win and loss rules (plan M10, Decision 2). `judge` checks them
//! at the end of every tick of the assault and pushes a `Verdict` when one holds;
//! `mission::resolve` turns it into `Phase::Resolved`.
//!
//! | Objective | Lost when | Won when |
//! |---|---|---|
//! | both | the attacker holds a `keep` sector | every wave has arrived and the attacker has no squad standing |
//! | both | the player's command post is destroyed | |
//! | both | the player has no squad standing | |
//! | `holdTheLine` | | `seconds` of the assault have passed |
//! | `demolish` | `seconds` have passed and a target stands | every target is destroyed |
//!
//! Losses are checked first. Standing is not routed. A sector is the attacker's once
//! `territory` hands it over, not while it's contested.

use serde::{Deserialize, Serialize};

use crate::bases;
use crate::content::Content;
use crate::core::clock::{Duration, Tick};
use crate::core::events::EventQueue;
use crate::core::ids::{DestructibleId, SectorId};
use crate::forces::{Side, Squads};
use crate::map::{DestructibleState, Map};
use crate::mission::{Mission, Phase, Waves};
use crate::territory::Territory;

/// The mission's objective, its names resolved.
#[derive(Clone, Debug, PartialEq)]
pub struct Objective {
    pub kind: ObjectiveKind,
    /// The sectors that must not fall: some of the defender's starting sectors.
    pub keep: Vec<SectorId>,
    /// From the assault's start: how long to hold, or the deadline for the bridges.
    pub seconds: Duration,
    pub score: ScoreRules,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ObjectiveKind {
    HoldTheLine,
    /// Blow every one of `bridges`.
    Demolish {
        bridges: Vec<DestructibleId>,
    },
}

impl ObjectiveKind {
    /// The bridges to blow (none for `holdTheLine`).
    pub fn bridges(&self) -> &[DestructibleId] {
        match self {
            ObjectiveKind::HoldTheLine => &[],
            ObjectiveKind::Demolish { bridges } => bridges,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            ObjectiveKind::HoldTheLine => "holdTheLine",
            ObjectiveKind::Demolish { .. } => "demolish",
        }
    }
}

/// How a win is scored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScoreRules {
    pub per: ScoreWeights,
    pub tiers: TierThresholds,
}

/// Points per unit of each score term.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ScoreWeights {
    /// Per starting sector held at the end.
    pub held: u32,
    /// Per sector retaken during the battle.
    pub retaken: u32,
    /// Per own soldier alive in a held, supplied sector.
    pub kept: u32,
    /// Per point of Supplies left.
    pub supplies: u32,
    /// Per second left on the objective's clock.
    pub seconds_left: u32,
}

/// The least score for each tier above Bronze (any win), rising.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TierThresholds {
    pub silver: u32,
    pub gold: u32,
    pub platinum: u32,
    pub diamond: u32,
}

/// How the battle ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum Outcome {
    Won { reason: WinReason },
    Lost { reason: LossReason },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum WinReason {
    /// The clock ran out with the line held.
    Held,
    /// Every wave came, and none of the attackers is left standing.
    AttackSpent,
    /// Every target bridge is down.
    BridgesDown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum LossReason {
    /// The attacker took a sector the player had to keep.
    SectorLost { sector: SectorId },
    /// None of the player's squads is left standing.
    ForceGone,
    /// The deadline passed with a target bridge standing.
    BridgesStanding,
    /// The command post was destroyed.
    CommandPost,
}

impl WinReason {
    /// Its index (the snapshot's reason bits).
    pub fn code(self) -> u32 {
        self as u32
    }
}

impl LossReason {
    /// Its index (the snapshot's reason bits).
    pub fn code(self) -> u32 {
        match self {
            LossReason::SectorLost { .. } => 0,
            LossReason::ForceGone => 1,
            LossReason::BridgesStanding => 2,
            LossReason::CommandPost => 3,
        }
    }
}

/// A rule held this tick: `mission::resolve` ends the battle with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub outcome: Outcome,
}

/// What `judge` reads.
pub struct Reads<'a> {
    pub mission: &'a Mission,
    pub phase: Phase,
    pub territory: &'a Territory,
    pub squads: &'a Squads,
    pub map: &'a Map,
    pub content: &'a Content,
    pub waves: Waves,
    pub clock: Tick,
}

/// Checks the rules at the end of the tick (`clock` is the tick being run): the first that
/// holds, losses first, becomes the verdict. Nothing in prep, nothing without an objective.
pub fn judge(r: &Reads<'_>, verdicts: &mut EventQueue<Verdict>) {
    let (Some(o), Phase::Assault { since }) = (&r.mission.objective, r.phase) else {
        return;
    };
    if let Some(outcome) = rule(o, since, r) {
        verdicts.push(Verdict { outcome });
    }
}

fn rule(o: &Objective, since: Tick, r: &Reads<'_>) -> Option<Outcome> {
    let player = r.mission.player;
    let lost = |reason| Some(Outcome::Lost { reason });
    let won = |reason| Some(Outcome::Won { reason });
    // The time at the end of this tick.
    let passed = r.clock.next().since(since) >= o.seconds;
    if r.mission.command_post.is_some() && bases::command_post(r.map, r.content, player).is_none() {
        return lost(LossReason::CommandPost);
    }
    if let Some(&sector) = o
        .keep
        .iter()
        .find(|&&s| r.territory.holder(s) == player.other())
    {
        return lost(LossReason::SectorLost { sector });
    }
    if !standing(r.squads, player) {
        return lost(LossReason::ForceGone);
    }
    let bridges = o.kind.bridges();
    let down = |b: &DestructibleId| r.map.destructible(*b).state == DestructibleState::Destroyed;
    if passed && !bridges.iter().all(down) {
        return lost(LossReason::BridgesStanding);
    }
    if !bridges.is_empty() && bridges.iter().all(down) {
        return won(WinReason::BridgesDown);
    }
    if r.waves == Waves::Done && !standing(r.squads, player.other()) {
        return won(WinReason::AttackSpent);
    }
    if passed && o.kind == ObjectiveKind::HoldTheLine {
        return won(WinReason::Held);
    }
    None
}

/// Whether `side` has a squad that isn't routed.
pub fn standing(squads: &Squads, side: Side) -> bool {
    squads
        .iter()
        .any(|(_, s)| s.side == side && !s.state.routed())
}

#[cfg(test)]
mod tests;
