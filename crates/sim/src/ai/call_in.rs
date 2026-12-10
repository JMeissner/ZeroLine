//! What the commander calls in (plan M9, Decision 10; plan M17), one cast a decision at
//! most, with the same orders, abilities and runner as the player's:
//!
//! 1. **Bombard** (`push::bombard`): the densest group it sees in a push's target.
//! 2. **Air strike**: a line along the densest group it sees in a target, flown from the
//!    side of its own squads, when at least `min` seen soldiers lie in the corridor and none
//!    of its own within `clear` × half its width of it. Only when it isn't shelling.
//! 3. **Drone**: a look at the rally point of a sector it could attack that it never saw,
//!    or saw longest ago and more than `stale` ago. Only when it calls in nothing else.
//!
//! Each only if the mission gives the side the ability, it's ready, a loaded asset reaches
//! (for one with assets), a plane has an air entry to come from, and the side can pay.

use crate::ai::Decision;
use crate::ai::picture::Picture;
use crate::ai::push::bombard;
use crate::ai::scoring;
use crate::ai::view::CommanderView;
use crate::content::{Bombard, CallIns, Drone, TargetDef};
use crate::core::ids::SectorId;
use crate::core::math::{Scalar, Vec2};
use crate::orders::{Command, Order, Target};

/// The one cast of this decision, if any, for pushes on `targets` (in order).
pub fn call_in(
    support: CallIns,
    picture: &Picture,
    targets: &[SectorId],
    view: &CommanderView<'_>,
    out: &mut Decision,
) {
    let cast = support
        .bombard
        .and_then(|b| targets.iter().find_map(|&t| bombard::bombard(view, b, t)))
        .or_else(|| {
            support
                .air_strike
                .and_then(|a| targets.iter().find_map(|&t| air_strike(view, a, t)))
        })
        .or_else(|| support.drone.and_then(|d| drone(view, picture, d)));
    if let Some(cast) = cast {
        out.commands.push(cast);
    }
}

/// The air strike on `target`, if the rule says to strike now.
fn air_strike(view: &CommanderView<'_>, rule: Bombard, target: SectorId) -> Option<Command> {
    let own = view.abilities().find(|a| a.ability == rule.ability)?;
    if !own.ready || view.command_points() < own.cost || !view.can_fly(rule.ability) {
        return None;
    }
    let TargetDef::Line { length, width } = view.ability_target(rule.ability) else {
        return None;
    };
    let seen: Vec<Vec2> = view
        .enemies()
        .filter(|s| view.sector_at(s.pos) == target)
        .map(|s| s.pos)
        .collect();
    let mine: Vec<Vec2> = view.own_soldiers().collect();
    let side = scoring::center_of(&view.own_squads().collect::<Vec<_>>())?;
    // The densest seen soldier: the most seen within half the corridor's length.
    let reach2 = (length / 2.0) * (length / 2.0);
    let (aim, _) = seen
        .iter()
        .map(|&p| {
            let near = seen
                .iter()
                .filter(|q| (**q - p).length_squared() <= reach2)
                .count();
            (p, near)
        })
        .max_by(|a, b| a.1.cmp(&b.1))?;
    let along = (aim - side).normalize_or_zero();
    if along == Vec2::ZERO {
        return None;
    }
    let from = aim - along * (length / 2.0);
    let to = aim + along * (length / 2.0);
    let half = width / 2.0;
    let hit = seen
        .iter()
        .filter(|&&p| to_segment(p, from, to) <= half)
        .count();
    if hit < usize::try_from(rule.min).unwrap_or(usize::MAX) {
        return None;
    }
    if mine
        .iter()
        .any(|&p| to_segment(p, from, to) <= rule.clear * half)
    {
        return None;
    }
    if !view.reaches(rule.ability, from) {
        return None;
    }
    Some(Command::new(Order::UseAbility {
        ability: rule.ability,
        target: Target::Line { from, toward: to },
    }))
}

/// The drone over the candidate it knows least, if it's worth a look.
fn drone(view: &CommanderView<'_>, picture: &Picture, rule: Drone) -> Option<Command> {
    let own = view.abilities().find(|a| a.ability == rule.ability)?;
    if !own.ready || view.command_points() < own.cost {
        return None;
    }
    let now = view.clock();
    // Never seen first, then the longest ago; ties: the lower ID.
    let (sector, _) = scoring::candidates(view)
        .into_iter()
        .map(|s| (s, picture.last_seen(s).map_or(0, |t| t.0.saturating_add(1))))
        .filter(|&(_, seen)| seen == 0 || now.0.saturating_sub(seen - 1) > rule.stale.0)
        .min_by_key(|&(s, seen)| (seen, s))?;
    let at = view.rally_point(sector);
    view.reaches(rule.ability, at).then(|| {
        Command::new(Order::UseAbility {
            ability: rule.ability,
            target: Target::Point { at },
        })
    })
}

/// The distance from `p` to the segment `a`–`b`.
fn to_segment(p: Vec2, a: Vec2, b: Vec2) -> Scalar {
    let ab = b - a;
    let len2 = ab.length_squared();
    if len2 <= 0.0 {
        return (p - a).length();
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    (p - (a + ab * t)).length()
}

#[cfg(test)]
mod tests;
