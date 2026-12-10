//! A push's fire support: its squads whose weapon lobs its rounds (a mortar, a rocket truck)
//! don't go in with the assault. Once the push launches, each is sent to a firing spot
//! `standoff` × its range back from the target's rally point, toward the staging point, one
//! of three across that line (`scoot` m apart) by its slot; it fires from there at what the
//! push sees. Whenever it starts reloading a salvo, it drives to whichever of the three is
//! farthest from where it stands ("shoot and scoot"). Every spot is derived from the push
//! and the squad, never stored: a squad ordered to one of its spots is in place.

use crate::ai::Decision;
use crate::ai::view::{CommanderView, OwnSquad};
use crate::content::DoctrineTuning;
use crate::core::ids::SectorId;
use crate::core::math::{Scalar, Vec2, vec2};
use crate::forces::{SquadOrder, SquadRef};
use crate::orders::{Command, Order};

/// How many steps toward the staging point a spot on ground its squad can't stand on is
/// moved, at most, before it falls back to the staging point itself.
const SNAP_STEPS: u16 = 10;

/// Whether `s` fires in support rather than going in.
pub(super) fn supports(view: &CommanderView<'_>, s: &OwnSquad) -> bool {
    view.lobs(s.unit)
}

/// The orders for the support squads among `squads` in an attack on `target` from
/// `staging`: to its firing spot one not yet sent there; to its farthest spot one that just
/// started reloading.
pub(super) fn orders(
    tuning: &DoctrineTuning,
    view: &CommanderView<'_>,
    squads: &[OwnSquad],
    target: SectorId,
    staging: Vec2,
    out: &mut Decision,
) {
    let now = view.clock().0;
    for s in squads.iter().filter(|s| supports(view, s)) {
        let spots = spots(tuning, view, s, target, staging);
        let placed = matches!(s.order, SquadOrder::MoveTo { to } if spots.contains(&to));
        let to = if !placed {
            spots[usize::try_from(s.squad.index % 3).unwrap_or(1)]
        } else if view
            .reloading_since(s.squad)
            .is_some_and(|since| now.saturating_sub(since.0) < tuning.period.0)
        {
            farthest(&spots, s.centroid)
        } else {
            continue;
        };
        out.commands.push(advance(s.squad, to));
    }
}

/// The three firing spots of `s` in an attack on `target` from `staging`, left to right
/// across the line from the target's rally point to the staging point.
fn spots(
    tuning: &DoctrineTuning,
    view: &CommanderView<'_>,
    s: &OwnSquad,
    target: SectorId,
    staging: Vec2,
) -> [Vec2; 3] {
    let rally = view.rally_point(target);
    let back = match (staging - rally).normalize_or_zero() {
        Vec2::ZERO => vec2(1.0, 0.0),
        b => b,
    };
    let across = vec2(-back.y, back.x);
    let fire = tuning.push.fire_support;
    let middle = rally + back * (fire.standoff * view.weapon_range(s.unit));
    let class = view.unit(s.unit).movement;
    [-1.0, 0.0, 1.0].map(|k: Scalar| {
        let spot = middle + across * (k * fire.scoot);
        (0..=SNAP_STEPS)
            .map(|i| spot + (staging - spot) * (Scalar::from(i) / Scalar::from(SNAP_STEPS)))
            .find(|&p| view.passable(class, p))
            .unwrap_or(staging)
    })
}

/// The spot farthest from `from` (the first of equals).
fn farthest(spots: &[Vec2; 3], from: Vec2) -> Vec2 {
    let mut best = spots[0];
    for &p in &spots[1..] {
        if (p - from).length_squared() > (best - from).length_squared() {
            best = p;
        }
    }
    best
}

fn advance(squad: SquadRef, to: Vec2) -> Command {
    Command::new(Order::Advance { squad, to })
}
