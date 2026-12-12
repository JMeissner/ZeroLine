//! What the commander calls in (plan M9, Decision 10; plans M17, M23), one cast a decision
//! at most, with the same orders, abilities and runner as the player's. In this order:
//!
//! 1. **Suppress**: the anti-air or radar it knows of that keeps it from flying a strike it
//!    wants (below), shelled so it can.
//! 2. **Bombard** (`push::bombard`): the densest group it sees in a push's target.
//! 3. **A strike from the air** (`aim`) on a push's target: at vehicles and guns
//!    (`precision`), at a group of soldiers (`strafe`), or an air strike along them. Only one
//!    worth its risk from the anti-air it knows of (`threat`); else it waits.
//! 4. **Hunt**: a building it knows of that abilities are cast from, or a radar.
//! 5. **Drop**: paratroopers behind a target.
//! 6. **Drone**: a look at the rally point of a sector it could attack that it never saw,
//!    or saw longest ago and more than `stale` ago.
//!
//! Each only if the mission gives the side the ability, it's ready, a loaded asset reaches
//! (for one with assets), a plane has an air entry to come from, and the side can pay.

use crate::ai::Decision;
use crate::ai::picture::Picture;
use crate::ai::push::bombard;
use crate::ai::scoring;
use crate::ai::threat::{Danger, Threats};
use crate::ai::view::{CommanderView, Flight};
use crate::content::{CallIns, Drone, Drop, StrikeAt};
use crate::core::clock::Duration;
use crate::core::ids::{AbilityDefId, SectorId};
use crate::core::math::{Scalar, Vec2};
use crate::orders::{Command, Order, Target};

mod aim;

/// What the commander decides its casts with.
#[derive(Clone, Copy)]
pub struct Caller<'a> {
    pub support: &'a CallIns,
    pub picture: &'a Picture,
    /// How long it remembers soldiers it saw.
    pub memory: Duration,
}

/// A strike from the air it wants to fly now.
enum Sortie {
    Flies(Command),
    /// Too dangerous, for these (the worst first).
    Waits(Vec<Danger>),
}

/// The one cast of this decision, if any, for pushes on `targets` (in order).
pub fn call_in(
    caller: Caller<'_>,
    targets: &[SectorId],
    view: &CommanderView<'_>,
    out: &mut Decision,
) {
    let support = caller.support;
    let threats = Threats::new(view, caller.picture.known(), support.air);
    let sortie = sortie(support, &threats, targets, view);
    let silence = match &sortie {
        Some(Sortie::Waits(dangers)) => suppress(support, dangers, view),
        _ => None,
    };
    let cast = silence
        .or_else(|| {
            support
                .bombard
                .and_then(|b| targets.iter().find_map(|&t| bombard::bombard(view, b, t)))
        })
        .or(match sortie {
            Some(Sortie::Flies(c)) => Some(c),
            _ => None,
        })
        .or_else(|| hunt(caller, &threats, view))
        .or_else(|| {
            support
                .drop
                .and_then(|d| drop(caller, d, &threats, targets, view))
        })
        .or_else(|| {
            support
                .drone
                .and_then(|d| drone(view, caller.picture, &threats, d))
        });
    out.commands.extend(cast);
}

/// The strike from the air it would fly now: the first wanted that's worth its risk, else
/// why the first wanted isn't.
fn sortie(
    support: &CallIns,
    threats: &Threats,
    targets: &[SectorId],
    view: &CommanderView<'_>,
) -> Option<Sortie> {
    let mut waits = None;
    for runs in aim::wanted(support, threats, targets, view) {
        let mut best: Option<(Scalar, Flight)> = None;
        for run in runs {
            let Some(way) = flight(view, &run) else {
                return Some(Sortie::Flies(run));
            };
            if threats.allows(view, &way) {
                return Some(Sortie::Flies(run));
            }
            let risk = threats.risk(view, &way);
            if best.as_ref().is_none_or(|(b, _)| risk < *b) {
                best = Some((risk, way));
            }
        }
        if let (None, Some((_, way))) = (&waits, best) {
            waits = Some(Sortie::Waits(threats.dangers(view, &way)));
        }
    }
    waits
}

/// The way a cast flies, if anything flies it.
fn flight(view: &CommanderView<'_>, cast: &Command) -> Option<Flight> {
    match cast.order {
        Order::UseAbility { ability, target } => view.flight(ability, target),
        _ => None,
    }
}

/// Shells the worst of `dangers` that one of `support.suppress` can hit.
fn suppress(support: &CallIns, dangers: &[Danger], view: &CommanderView<'_>) -> Option<Command> {
    dangers.iter().find_map(|d| {
        support
            .suppress
            .iter()
            .find_map(|s| strike_at(view, *s, d.at))
    })
}

/// Strikes the standing building it knows of that's nearest its squads, a radar first.
fn hunt(caller: Caller<'_>, threats: &Threats, view: &CommanderView<'_>) -> Option<Command> {
    if caller.support.hunt.is_empty() {
        return None;
    }
    let from = scoring::center_of(&view.own_squads().collect::<Vec<_>>())?;
    let mut known: Vec<_> = caller.picture.known().standing(view).collect();
    known.sort_by(|a, b| {
        let radar = |d| view.radar(d).is_none();
        radar(a.def).cmp(&radar(b.def)).then(
            (a.at - from)
                .length_squared()
                .total_cmp(&(b.at - from).length_squared()),
        )
    });
    known.iter().find_map(|k| {
        caller.support.hunt.iter().find_map(|s| {
            let cast = strike_at(view, *s, k.at)?;
            let worth = flight(view, &cast).is_none_or(|f| threats.allows(view, &f));
            worth.then_some(cast)
        })
    })
}

/// `s` at `at`, if it can be cast there and none of its own soldiers stand too near.
fn strike_at(view: &CommanderView<'_>, s: StrikeAt, at: Vec2) -> Option<Command> {
    let radius = view.castable(s.ability)?.radius;
    if !view.reaches(s.ability, at) || view.own_within(at, s.clear * radius) {
        return None;
    }
    Some(cast(s.ability, at))
}

/// Paratroopers at the rally point of the sector behind the first target that has one it
/// remembers no more than `most` of the enemy in, and that they can be flown to.
fn drop(
    caller: Caller<'_>,
    rule: Drop,
    threats: &Threats,
    targets: &[SectorId],
    view: &CommanderView<'_>,
) -> Option<Command> {
    view.castable(rule.ability)?;
    targets.iter().find_map(|&t| {
        let sector = scoring::behind(view, t)?;
        let known = caller
            .picture
            .remembered(sector, view.clock(), caller.memory);
        let at = view.rally_point(sector);
        // Not where its own already are.
        let taken = view.own_soldiers().any(|p| view.sector_at(p) == sector);
        if u32::from(known) > rule.most || taken || !view.reaches(rule.ability, at) {
            return None;
        }
        let cast = cast(rule.ability, at);
        let worth = flight(view, &cast).is_none_or(|f| threats.allows(view, &f));
        worth.then_some(cast)
    })
}

/// The drone over the candidate it knows least that it can be flown to, if it's worth a look.
fn drone(
    view: &CommanderView<'_>,
    picture: &Picture,
    threats: &Threats,
    rule: Drone,
) -> Option<Command> {
    view.castable(rule.ability)?;
    let now = view.clock();
    // Never seen first, then the longest ago; ties: the lower ID.
    let mut unseen: Vec<(u32, SectorId)> = scoring::candidates(view)
        .into_iter()
        .map(|s| (picture.last_seen(s).map_or(0, |t| t.0.saturating_add(1)), s))
        .filter(|&(seen, _)| seen == 0 || now.0.saturating_sub(seen - 1) > rule.stale.0)
        .collect();
    unseen.sort_unstable();
    unseen
        .into_iter()
        .map(|(_, s)| cast(rule.ability, view.rally_point(s)))
        .find(|c| flight(view, c).is_none_or(|f| threats.allows(view, &f)))
        .filter(|c| match c.order {
            Order::UseAbility {
                target: Target::Point { at },
                ..
            } => view.reaches(rule.ability, at),
            _ => false,
        })
}

/// `ability` on the point `at`.
fn cast(ability: AbilityDefId, at: Vec2) -> Command {
    Command::new(Order::UseAbility {
        ability,
        target: Target::Point { at },
    })
}

#[cfg(test)]
mod air_tests;
#[cfg(test)]
mod tests;
