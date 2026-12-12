//! The sim's outcomes, in words: one battle's (`decided`) and the summary's counts by tier
//! and by reason (`objectives`).

use std::fmt::Write as _;

use sim::MapDef;
use sim::forces::Side;

use crate::battle::Result;

/// `7:40`.
fn clock(seconds: f32) -> String {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // whole seconds
    let s = seconds.max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

/// The tier's name: `Gold`.
fn tier(t: sim::score::Tier) -> &'static str {
    use sim::score::Tier;
    match t {
        Tier::Bronze => "Bronze",
        Tier::Silver => "Silver",
        Tier::Gold => "Gold",
        Tier::Platinum => "Platinum",
        Tier::Diamond => "Diamond",
    }
}

/// Why a battle was lost, for the summary: the sector's name, `force gone`, `bridges
/// standing` or `command post`.
fn loss(map: &MapDef, reason: sim::objectives::LossReason) -> String {
    use sim::objectives::LossReason;
    match reason {
        LossReason::SectorLost { sector } => map
            .sectors
            .get(sector.index())
            .map_or_else(|| format!("sector {}", sector.0), |s| s.name.clone()),
        LossReason::ForceGone => "force gone".into(),
        LossReason::BridgesStanding => "bridges standing".into(),
        LossReason::CommandPost => "command post".into(),
    }
}

/// The sim's outcome: `won: held 600 s · Gold 2,610` or `lost: Church hill 7:40 · breach
/// Old town 3:05 (massing 2:10), 3 broke`.
pub(super) fn decided(map: &MapDef, result: &sim::mission::MissionResult) -> String {
    use sim::objectives::{Outcome as Sim, WinReason};
    let at =
        |tick: u32| clock(sim::core::clock::Duration(tick.saturating_sub(result.since)).seconds());
    let mut s = match result.outcome {
        Sim::Won { reason } => {
            let how = match reason {
                WinReason::Held => "held",
                WinReason::AttackSpent => "attack spent",
                WinReason::BridgesDown => "bridges down",
            };
            let card = result
                .card
                .as_ref()
                .map_or_else(String::new, |c| format!(" · {} {}", tier(c.tier), c.total));
            format!("won: {how} {:.0} s{card}", result.held)
        }
        Sim::Lost { reason } => format!("lost: {} {}", loss(map, reason), clock(result.held)),
    };
    let wired: Vec<String> = result
        .moments
        .iter()
        .filter_map(|t| match t.moment {
            sim::record::Moment::Wired {
                side: Side::Defender,
                bridge,
            } => {
                let name = map
                    .destructibles
                    .get(bridge.index())
                    .map_or("?", |d| d.name());
                Some(format!("{name} {}", at(t.tick)))
            }
            _ => None,
        })
        .collect();
    if !wired.is_empty() {
        let _ = write!(
            s,
            " · wired {} · blown {}",
            wired.join(", "),
            result.counts.blown
        );
    }
    if let Some(b) = &result.breach {
        let name = map
            .sectors
            .get(b.sector.index())
            .map_or("?", |s| s.name.as_str());
        let _ = write!(s, " · breach {name} {}", at(b.taken));
        if let Some(r) = b.reported {
            let _ = write!(s, " (massing {})", at(r));
        }
        if b.broke + b.destroyed > 0 {
            let _ = write!(s, ", {} broke, {} destroyed", b.broke, b.destroyed);
        }
    }
    s
}

/// With an objective, the sim's outcomes: `won 13 (Diamond 1, Gold 4, Silver 5, Bronze 3) ·
/// lost 7 (Church hill 4, West road 2, force gone 1) · unresolved 0 · `. Empty without.
pub(super) fn objectives(map: &MapDef, results: &[Result]) -> String {
    use sim::objectives::Outcome as Sim;
    use sim::score::Tier;
    if !results.iter().any(|r| r.objective) {
        return String::new();
    }
    let mut tiers: Vec<(Tier, usize)> = Vec::new();
    let mut losses: Vec<(String, usize)> = Vec::new();
    let (mut won, mut lost) = (0, 0);
    for r in results.iter().filter_map(|r| r.decided.as_ref()) {
        match r.outcome {
            Sim::Won { .. } => {
                won += 1;
                let t = r.card.as_ref().map_or(Tier::Bronze, |c| c.tier);
                match tiers.iter_mut().find(|(k, _)| *k == t) {
                    Some((_, n)) => *n += 1,
                    None => tiers.push((t, 1)),
                }
            }
            Sim::Lost { reason } => {
                lost += 1;
                let why = loss(map, reason);
                match losses.iter_mut().find(|(k, _)| *k == why) {
                    Some((_, n)) => *n += 1,
                    None => losses.push((why, 1)),
                }
            }
        }
    }
    tiers.sort_by_key(|t| std::cmp::Reverse(t.0));
    losses.sort_by_key(|l| std::cmp::Reverse(l.1));
    let named = |items: Vec<String>| {
        if items.is_empty() {
            String::new()
        } else {
            format!(" ({})", items.join(", "))
        }
    };
    let unresolved = results.iter().filter(|r| r.decided.is_none()).count();
    format!(
        "won {won}{} · lost {lost}{} · unresolved {unresolved} · ",
        named(
            tiers
                .iter()
                .map(|(t, n)| format!("{} {n}", tier(*t)))
                .collect()
        ),
        named(losses.iter().map(|(w, n)| format!("{w} {n}")).collect()),
    )
}
