//! The score of a win (plan M10, Decision 8): terms counted from the frozen world and the
//! record, weighted by the mission, and the tier the total reaches. A loss has none.

use serde::Serialize;

use crate::core::clock::Duration;
use crate::forces::Forces;
use crate::map::Map;
use crate::mission::Mission;
use crate::objectives::{Objective, ScoreRules, WinReason};
use crate::record::Record;
use crate::territory::Territory;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum Tier {
    Bronze,
    Silver,
    Gold,
    Platinum,
    Diamond,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum TermKind {
    /// Starting sectors the player holds at the end.
    Held,
    /// Sectors retaken during the battle.
    Retaken,
    /// Own soldiers alive in a held sector connected to the player's home.
    Kept,
    /// Supplies left.
    Supplies,
    /// Seconds left on the objective's clock.
    SecondsLeft,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Term {
    pub kind: TermKind,
    pub count: u32,
    pub points: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct ScoreCard {
    pub terms: Vec<Term>,
    pub total: u32,
    pub tier: Tier,
}

/// What the card is counted from.
pub struct Reads<'a> {
    pub mission: &'a Mission,
    pub objective: &'a Objective,
    pub record: &'a Record,
    pub territory: &'a Territory,
    pub forces: &'a Forces,
    pub map: &'a Map,
    /// The player's Supplies left.
    pub supplies: u32,
    /// How long the assault lasted.
    pub held: Duration,
    pub reason: WinReason,
}

/// The score card of a win.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // whole seconds, small
pub fn card(r: &Reads<'_>) -> ScoreCard {
    let player = r.mission.player;
    let held = r
        .mission
        .starting
        .of(player)
        .iter()
        .filter(|&&s| r.territory.holder(s) == player)
        .count() as u32;
    // Home, and the sectors the player holds that it can walk to from there: soldiers cut off
    // behind a blown bridge, or in the enemy's sectors, weren't brought back.
    let home = r.map.sectors.sector_at(r.mission.home.get(player));
    let connected = if r.territory.holder(home) == player {
        r.territory.connected(r.map, home)
    } else {
        vec![false; r.map.sectors.len()]
    };
    let kept = r
        .forces
        .agents
        .iter()
        .filter(|(_, a)| {
            r.forces
                .squads
                .get(a.squad)
                .is_some_and(|s| s.side == player)
                && connected[r.map.sectors.sector_at(a.pos).index()]
        })
        .count() as u32;
    let seconds_left = match r.reason {
        WinReason::Held => 0,
        WinReason::AttackSpent | WinReason::BridgesDown => {
            r.objective.seconds.0.saturating_sub(r.held.0) / crate::core::clock::TICKS_PER_SECOND
        }
    };
    let ScoreRules { per, tiers } = r.objective.score;
    let terms = vec![
        term(TermKind::Held, held, per.held),
        term(TermKind::Retaken, r.record.counts().retaken, per.retaken),
        term(TermKind::Kept, kept, per.kept),
        term(TermKind::Supplies, r.supplies, per.supplies),
        term(TermKind::SecondsLeft, seconds_left, per.seconds_left),
    ];
    let total = terms
        .iter()
        .map(|t| t.points)
        .fold(0u32, u32::saturating_add);
    let tier = [
        (tiers.diamond, Tier::Diamond),
        (tiers.platinum, Tier::Platinum),
        (tiers.gold, Tier::Gold),
        (tiers.silver, Tier::Silver),
    ]
    .into_iter()
    .find(|&(at, _)| total >= at)
    .map_or(Tier::Bronze, |(_, t)| t);
    ScoreCard { terms, total, tier }
}

fn term(kind: TermKind, count: u32, per: u32) -> Term {
    Term {
        kind,
        count,
        points: count.saturating_mul(per),
    }
}

#[cfg(test)]
mod tests;
