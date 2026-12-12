//! How the commander aims its strikes from the air (plans M17, M23): what it sees in a
//! push's target decides what it wants to fly, and how. The risk is weighed afterwards
//! (`call_in::sortie`).

use crate::ai::push::bombard;
use crate::ai::scoring;
use crate::ai::threat::Threats;
use crate::ai::view::CommanderView;
use crate::content::{Bombard, CallIns, TargetDef};
use crate::core::ids::SectorId;
use crate::core::math::{PI, Scalar, Vec2};
use crate::orders::{Command, Order, Target};

/// The headings an air strike is tried along once there's anti-air to avoid, off the line
/// from its own squads, rad: straight, then farther and farther to either side.
const HEADINGS: [Scalar; 6] = [0.0, PI / 6.0, -PI / 6.0, PI / 3.0, -PI / 3.0, PI / 2.0];

/// Every strike from the air worth flying at what it sees in `targets`, in the order it
/// prefers them: each as the runs it could be flown along, the plainest first.
pub(super) fn wanted(
    support: &CallIns,
    threats: &Threats,
    targets: &[SectorId],
    view: &CommanderView<'_>,
) -> Vec<Vec<Command>> {
    let at = |aim: &dyn Fn(SectorId) -> Option<Command>| targets.iter().find_map(|&t| aim(t));
    let vehicles = support
        .precision
        .iter()
        .filter_map(|&p| at(&|t| precision(view, p, t)).map(|c| vec![c]));
    let groups = support
        .strafe
        .iter()
        .filter_map(|&b| at(&|t| bombard::bombard(view, b, t)).map(|c| vec![c]));
    let headings = if threats.none() {
        &HEADINGS[..1]
    } else {
        &HEADINGS[..]
    };
    let strike = support.air_strike.and_then(|a| {
        targets
            .iter()
            .map(|&t| air_strike(view, a, t, headings))
            .find(|runs| !runs.is_empty())
    });
    vehicles.chain(groups).chain(strike).collect()
}

/// `rule`'s ability on the heaviest vehicle or gun it sees in `target` (armor, then health),
/// if its zone there holds at least `min` of them.
fn precision(view: &CommanderView<'_>, rule: Bombard, target: SectorId) -> Option<Command> {
    let own = view.castable(rule.ability)?;
    let seen: Vec<(Vec2, (u8, Scalar))> = view
        .enemies()
        .filter(|s| view.sector_at(s.pos) == target && view.vehicle(s.unit))
        .map(|s| {
            let unit = view.unit(s.unit);
            (s.pos, (unit.armor, unit.health))
        })
        .collect();
    let (aim, _) = seen
        .iter()
        .filter(|(p, _)| view.reaches(rule.ability, *p))
        .copied()
        .reduce(|best, v| {
            let heavier = v.1.0 > best.1.0 || (v.1.0 == best.1.0 && v.1.1 > best.1.1);
            if heavier { v } else { best }
        })?;
    let r2 = own.radius * own.radius;
    let there = seen
        .iter()
        .filter(|(p, _)| (*p - aim).length_squared() <= r2)
        .count();
    if there < usize::try_from(rule.min).unwrap_or(usize::MAX)
        || view.own_within(aim, rule.clear * own.radius)
    {
        return None;
    }
    Some(super::cast(rule.ability, aim))
}

/// The air strikes on the densest group it sees in `target` worth flying, along `headings`
/// off the line from its own squads to it: those with at least `min` seen soldiers in the
/// corridor, and none of its own within `clear` × half its width of it.
fn air_strike(
    view: &CommanderView<'_>,
    rule: Bombard,
    target: SectorId,
    headings: &[Scalar],
) -> Vec<Command> {
    let none = Vec::new();
    if view.castable(rule.ability).is_none() {
        return none;
    }
    let TargetDef::Line { length, width } = view.ability_target(rule.ability) else {
        return none;
    };
    let seen: Vec<Vec2> = view
        .enemies()
        .filter(|s| view.sector_at(s.pos) == target)
        .map(|s| s.pos)
        .collect();
    let mine: Vec<Vec2> = view.own_soldiers().collect();
    let Some(side) = scoring::center_of(&view.own_squads().collect::<Vec<_>>()) else {
        return none;
    };
    // The densest seen soldier: the most seen within half the corridor's length.
    let reach2 = (length / 2.0) * (length / 2.0);
    let Some((aim, _)) = seen
        .iter()
        .map(|&p| {
            let near = seen
                .iter()
                .filter(|q| (**q - p).length_squared() <= reach2)
                .count();
            (p, near)
        })
        .max_by(|a, b| a.1.cmp(&b.1))
    else {
        return none;
    };
    let straight = (aim - side).normalize_or_zero();
    if straight == Vec2::ZERO {
        return none;
    }
    let half = width / 2.0;
    headings
        .iter()
        .filter_map(|&turn| {
            let along = if turn == 0.0 {
                straight
            } else {
                Vec2::from_angle(straight.angle() + turn)
            };
            let from = aim - along * (length / 2.0);
            let to = aim + along * (length / 2.0);
            let hit = seen
                .iter()
                .filter(|&&p| to_segment(p, from, to) <= half)
                .count();
            let worth = hit >= usize::try_from(rule.min).unwrap_or(usize::MAX)
                && !mine
                    .iter()
                    .any(|&p| to_segment(p, from, to) <= rule.clear * half)
                && view.reaches(rule.ability, from);
            worth.then(|| {
                Command::new(Order::UseAbility {
                    ability: rule.ability,
                    target: Target::Line { from, toward: to },
                })
            })
        })
        .collect()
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
