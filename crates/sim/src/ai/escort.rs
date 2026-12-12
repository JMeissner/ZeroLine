//! The push's anti-air (plan M23): squads whose weapon reaches a jet don't go in with the
//! rest. While a push gathers they stand `standoff` m behind its staging place; once it goes
//! in they follow its main body at that distance, on ground their side holds, so the AA
//! covers the push without leading it. With several pushes on, each escort covers the
//! nearest with room for it.
//!
//! The methods (`ai::method`) never see them: they command the line (`line`). A doctrine
//! without `push.escort` has none, and its AA goes in like everyone else.

use crate::ai::Decision;
use crate::ai::effort::Effort;
use crate::ai::push::Push;
use crate::ai::scoring;
use crate::ai::view::{CommanderView, OwnSquad};
use crate::content::{DoctrineTuning, EscortDef};
use crate::core::math::{Scalar, Vec2, vec2};
use crate::forces::SquadOrder;
use crate::orders::{Command, Order};

/// An escort is sent on once its place is this far from where it was sent, m.
const RESEND: Scalar = 40.0;
/// How many steps back toward the push's staging place a spot is moved, at most, until its
/// side holds it and the escort can stand there.
const BACK_STEPS: u16 = 10;

/// What escorts cover: where it is, which way it's going, and where it came from.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Body {
    at: Vec2,
    goal: Vec2,
    from: Vec2,
}

/// Whether `s` escorts the push rather than going in.
fn escorts(tuning: &DoctrineTuning, view: &CommanderView<'_>, s: &OwnSquad) -> bool {
    tuning.push.escort.is_some() && view.anti_air(s.unit)
}

/// The squads a method commands: its own that aren't shaken, but the escorts.
pub fn line(tuning: &DoctrineTuning, view: &CommanderView<'_>) -> Vec<OwnSquad> {
    view.own_squads()
        .filter(|s| !s.shaken() && !escorts(tuning, view, s))
        .collect()
}

/// Sends each escort to its place behind the effort it covers, when it's not on its way
/// there already.
pub fn orders(
    tuning: &DoctrineTuning,
    efforts: &[Effort],
    view: &CommanderView<'_>,
    out: &mut Decision,
) {
    let Some(rule) = tuning.push.escort else {
        return;
    };
    let squads: Vec<OwnSquad> = view
        .own_squads()
        .filter(|s| !s.shaken() && escorts(tuning, view, s))
        .collect();
    let bodies: Vec<Body> = efforts.iter().filter_map(|e| body(e, view)).collect();
    if squads.is_empty() || bodies.is_empty() {
        return;
    }
    for (body, mine) in bodies.iter().zip(shares(&bodies, &squads)) {
        for (i, s) in mine.iter().enumerate() {
            let to = place(rule, *body, i, mine.len(), s, view);
            let going =
                matches!(s.order, SquadOrder::MoveTo { to: t } if (t - to).length() <= RESEND);
            if !going {
                out.commands
                    .push(Command::new(Order::Advance { squad: s.squad, to }));
            }
        }
    }
}

/// What an effort gives its escorts to cover; `None` for one that moves without them (a
/// decoy, a race past the target, infiltrators).
fn body(effort: &Effort, view: &CommanderView<'_>) -> Option<Body> {
    let (at, target, from) = match effort {
        Effort::Pushing(p @ Push::Attacking { target, .. }) => {
            let goal = view.rally_point(*target);
            let going: Vec<OwnSquad> = view
                .own_squads()
                .filter(|s| s.order == SquadOrder::Assault { to: goal })
                .collect();
            let at = scoring::center_of(&going).unwrap_or(p.staging());
            (at, *target, p.staging())
        }
        Effort::Pushing(p) => (p.staging(), p.target(), p.staging()),
        Effort::Probing {
            assembly, probes, ..
        } => (*assembly, probes.first()?.target, *assembly),
        Effort::Assembling { target, at, .. } => (*at, *target, *at),
        Effort::Sieging { target, line, .. } => (*line, *target, *line),
        Effort::Waiting
        | Effort::Fixing { .. }
        | Effort::Thrusting { .. }
        | Effort::Decoy { .. }
        | Effort::Infiltrating { .. } => return None,
    };
    Some(Body {
        at,
        goal: view.rally_point(target),
        from,
    })
}

/// Each body's escorts: the nearest pairs first, at most an even share each.
fn shares<'s>(bodies: &[Body], squads: &'s [OwnSquad]) -> Vec<Vec<&'s OwnSquad>> {
    let room = squads.len().div_ceil(bodies.len());
    let mut pairs: Vec<(Scalar, usize, usize)> = Vec::new();
    for (k, s) in squads.iter().enumerate() {
        for (i, b) in bodies.iter().enumerate() {
            pairs.push(((s.centroid - b.at).length_squared(), k, i));
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut of: Vec<Option<usize>> = vec![None; squads.len()];
    let mut taken = vec![0; bodies.len()];
    for (_, k, i) in pairs {
        if of[k].is_none() && taken[i] < room {
            of[k] = Some(i);
            taken[i] += 1;
        }
    }
    (0..bodies.len())
        .map(|i| {
            squads
                .iter()
                .zip(&of)
                .filter(|(_, b)| **b == Some(i))
                .map(|(s, _)| s)
                .collect()
        })
        .collect()
}

/// The place of the `i`-th of `n` escorts of `body`: `standoff` behind it, side by side.
#[allow(clippy::cast_precision_loss)] // a few escorts
fn place(
    rule: EscortDef,
    body: Body,
    i: usize,
    n: usize,
    s: &OwnSquad,
    view: &CommanderView<'_>,
) -> Vec2 {
    let ahead = (body.goal - body.at).normalize_or_zero();
    let across = vec2(-ahead.y, ahead.x);
    let side = (i as Scalar - (n - 1) as Scalar / 2.0) * rule.spacing;
    let spot = body.at - ahead * rule.standoff + across * side;
    let class = view.unit(s.unit).movement;
    (0..=BACK_STEPS)
        .map(|k| spot.lerp(body.from, Scalar::from(k) / Scalar::from(BACK_STEPS)))
        .find(|&p| {
            view.passable(class, p)
                && !view.built_on(p)
                && view.sector(view.sector_at(p)).holder == view.side()
        })
        .unwrap_or(body.from)
}

#[cfg(test)]
mod tests;
