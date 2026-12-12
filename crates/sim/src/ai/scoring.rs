//! Sector scoring, shared by every doctrine (plan M8, Decisions 5 and 6): which enemy
//! sectors the commander could attack, where it would gather for each, and how good each
//! is. The weights are the doctrine's.
//!
//! - **Candidates:** sectors the enemy holds that border one the commander holds over a
//!   border some movement class can cross (foot, on River town: a blown bridge cuts it, a
//!   ford doesn't).
//! - **Staging place:** among the commander's sectors bordering the target over such a
//!   border, the staging point (or rally point) nearest the target's rally point; ties:
//!   the lower sector ID.
//! - **Score:** Σ weight × term, each term 0–1: `weakness` (1 − the enemy remembered in it
//!   and half of what's remembered next to it, against the most of any candidate), `depth`
//!   (1 − its steps to the enemy's home over the sector count), `reach` (1 − the distance
//!   from the commander's squads to its staging place over the map's diagonal),
//!   `persistence` (1 for the current target), `armorSafety` (1 − the anti-tank weapons
//!   remembered in and around it against the most of any candidate, weighed by the share of
//!   the squads that are armor: armor stays out of AT's way), `fresh` (1 − the soldiers it
//!   has lost there against the most of any candidate: it avoids what cost it most).
//! - **Pick:** the best; when others are within `tie` of it, the rng picks among them.

use crate::ai::ledger::Ledger;
use crate::ai::picture::{Picture, Role};
use crate::ai::view::{CommanderView, OwnSquad};
use crate::content::Targeting;
use crate::core::clock::Duration;
use crate::core::ids::{MovementClassId, SectorId};
use crate::core::math::{Scalar, Vec2};
use crate::core::rng::Rng;

/// One candidate's terms and total.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scores {
    pub sector: SectorId,
    pub weakness: Scalar,
    pub depth: Scalar,
    pub reach: Scalar,
    pub persistence: Scalar,
    pub armor_safety: Scalar,
    pub fresh: Scalar,
    pub total: Scalar,
}

/// What a doctrine weighs the candidates with: what it remembers seeing and suffering, and
/// its targeting.
#[derive(Clone, Copy)]
pub struct Weighing<'a> {
    pub picture: &'a Picture,
    pub ledger: &'a Ledger,
    pub targeting: Targeting,
}

/// The sectors on the other side of each border some class can cross from `sector`.
fn crossable_neighbours<'v>(
    view: &'v CommanderView<'_>,
    sector: SectorId,
) -> impl Iterator<Item = SectorId> + 'v {
    view.borders()
        .iter()
        .enumerate()
        .filter(move |(i, _)| view.crossable_by_any(*i))
        .filter_map(move |(_, b)| {
            if b.a == sector {
                Some(b.b)
            } else if b.b == sector {
                Some(b.a)
            } else {
                None
            }
        })
}

/// The enemy sectors bordering the commander's over a crossable border, in sector order.
pub fn candidates(view: &CommanderView<'_>) -> Vec<SectorId> {
    let me = view.side();
    view.sectors()
        .filter(|&s| view.sector(s).holder != me)
        .filter(|&s| crossable_neighbours(view, s).any(|n| view.sector(n).holder == me))
        .collect()
}

/// Whether movement class `class` can cross into `target` from ground the commander holds.
pub fn reaches(view: &CommanderView<'_>, class: MovementClassId, target: SectorId) -> bool {
    let me = view.side();
    view.borders()
        .iter()
        .zip(view.crossable(class))
        .any(|(b, &crossable)| {
            let other = if b.a == target {
                b.b
            } else if b.b == target {
                b.a
            } else {
                return false;
            };
            crossable && view.sector(other).holder == me
        })
}

/// Where the commander gathers for `target` (`None` if it's not a candidate).
pub fn staging_place(view: &CommanderView<'_>, target: SectorId) -> Option<Vec2> {
    let me = view.side();
    let goal = view.rally_point(target);
    let mut from: Vec<SectorId> = crossable_neighbours(view, target)
        .filter(|&n| view.sector(n).holder == me)
        .collect();
    from.sort_unstable();
    from.dedup();
    from.into_iter()
        .map(|s| view.staging_point(s))
        // `min_by` keeps the first of equal elements: the lower sector ID.
        .min_by(|a, b| {
            (*a - goal)
                .length_squared()
                .total_cmp(&(*b - goal).length_squared())
        })
}

/// Steps from each sector to the enemy's home sector over crossable borders (`None`:
/// unreachable).
pub fn steps_to_enemy_home(view: &CommanderView<'_>) -> Vec<Option<u32>> {
    let home = view.sector_at(view.home().get(view.side().other()));
    let mut steps: Vec<Option<u32>> = vec![None; view.sector_count()];
    steps[home.index()] = Some(0);
    let mut frontier = vec![home];
    let mut depth = 0;
    while !frontier.is_empty() {
        depth += 1;
        let mut next = Vec::new();
        for s in frontier {
            for n in crossable_neighbours(view, s) {
                if steps[n.index()].is_none() {
                    steps[n.index()] = Some(depth);
                    next.push(n);
                }
            }
        }
        frontier = next;
    }
    steps
}

/// The enemy's sector behind `through`: bordering it, not one the commander could attack
/// already, the fewest steps from the enemy's home (ties: the lower ID).
pub fn behind(view: &CommanderView<'_>, through: SectorId) -> Option<SectorId> {
    let me = view.side();
    let candidates = candidates(view);
    let steps = steps_to_enemy_home(view);
    view.borders()
        .iter()
        .enumerate()
        .filter(|(i, _)| view.crossable_by_any(*i))
        .filter_map(|(_, b)| {
            if b.a == through {
                Some(b.b)
            } else if b.b == through {
                Some(b.a)
            } else {
                None
            }
        })
        .filter(|&s| view.sector(s).holder != me && !candidates.contains(&s))
        .min_by_key(|s| (steps[s.index()].unwrap_or(u32::MAX), *s))
}

/// The mean centroid of `squads`, if there are any.
#[allow(clippy::cast_precision_loss)] // squad counts are small
pub fn center_of(squads: &[OwnSquad]) -> Option<Vec2> {
    let (sum, n) = squads
        .iter()
        .fold((Vec2::ZERO, 0u32), |(s, n), q| (s + q.centroid, n + 1));
    (n > 0).then(|| sum / n as Scalar)
}

/// The share of `squads` that are armor, 0–1.
#[allow(clippy::cast_precision_loss)] // squad counts are small
fn armor_of(view: &CommanderView<'_>, squads: &[OwnSquad]) -> Scalar {
    if squads.is_empty() {
        return 0.0;
    }
    let armor = squads
        .iter()
        .filter(|s| view.unit(s.unit).armored())
        .count();
    armor as Scalar / squads.len() as Scalar
}

/// The enemy remembered in `sector`, and half of what's remembered in the enemy's sectors
/// next to it: the threat `weakness` weighs. With `role`, only soldiers of that role.
pub fn threat_of(
    view: &CommanderView<'_>,
    picture: &Picture,
    memory: Duration,
    sector: SectorId,
    role: Option<Role>,
) -> Scalar {
    let me = view.side();
    let now = view.clock();
    let remembered = |s: SectorId| {
        Scalar::from(match role {
            None => picture.remembered(s, now, memory),
            Some(role) => picture.remembered_role(s, role, now, memory),
        })
    };
    let next: Scalar = view
        .borders()
        .iter()
        .filter_map(|b| {
            if b.a == sector {
                Some(b.b)
            } else if b.b == sector {
                Some(b.a)
            } else {
                None
            }
        })
        .filter(|&n| view.sector(n).holder != me)
        .map(remembered)
        .sum();
    remembered(sector) + 0.5 * next
}

/// The enemy remembered in and next to `sector` (`threat_of` every role).
pub fn threat(
    view: &CommanderView<'_>,
    picture: &Picture,
    memory: Duration,
    sector: SectorId,
) -> Scalar {
    threat_of(view, picture, memory, sector, None)
}

/// Every candidate's scores, in sector order. `current` is the target the doctrine is
/// on, if any. `reach` is from all its free squads, and `armorSafety` weighs by their armor.
pub fn score(
    view: &CommanderView<'_>,
    weighing: Weighing<'_>,
    current: Option<SectorId>,
) -> Vec<Scores> {
    let free: Vec<OwnSquad> = view.own_squads().filter(|s| !s.shaken()).collect();
    score_around(view, weighing, current, &free)
}

/// 1 − each value against the most of them (1 for every one when the most is 0).
fn against_most(values: &[Scalar]) -> Vec<Scalar> {
    let most = values.iter().copied().fold(0.0, Scalar::max);
    values
        .iter()
        .map(|&v| if most > 0.0 { 1.0 - v / most } else { 1.0 })
        .collect()
}

/// `score`, with `reach` from `squads` (some of the squads: one effort's) and
/// `armorSafety` weighed by their armor.
#[allow(clippy::cast_precision_loss)] // sector counts and soldier counts are small
pub fn score_around(
    view: &CommanderView<'_>,
    weighing: Weighing<'_>,
    current: Option<SectorId>,
    squads: &[OwnSquad],
) -> Vec<Scores> {
    let Weighing {
        picture,
        ledger,
        targeting,
    } = weighing;
    let (memory, weights) = (targeting.memory, targeting.weights);
    let center = center_of(squads);
    let armor = armor_of(view, squads);
    let candidates = candidates(view);
    let threats: Vec<Scalar> = candidates
        .iter()
        .map(|&c| threat(view, picture, memory, c))
        .collect();
    let at: Vec<Scalar> = candidates
        .iter()
        .map(|&c| threat_of(view, picture, memory, c, Some(Role::AntiTank)))
        .collect();
    #[allow(clippy::cast_precision_loss)] // soldier counts
    let lost: Vec<Scalar> = candidates
        .iter()
        .map(|&c| ledger.lost(c) as Scalar)
        .collect();
    let (weakness, armor_safety, fresh) = (
        against_most(&threats),
        against_most(&at),
        against_most(&lost),
    );
    let steps = steps_to_enemy_home(view);
    let count = view.sector_count().max(1) as Scalar;
    let bounds = view.bounds();
    let diagonal = Vec2 {
        x: bounds.width,
        y: bounds.height,
    }
    .length()
    .max(1.0);
    candidates
        .iter()
        .enumerate()
        .map(|(i, &sector)| {
            let depth = steps[sector.index()].map_or(0.0, |n| 1.0 - n as Scalar / count);
            let reach = match (center, staging_place(view, sector)) {
                (Some(c), Some(at)) => (1.0 - (at - c).length() / diagonal).max(0.0),
                _ => 0.0,
            };
            let persistence = if current == Some(sector) { 1.0 } else { 0.0 };
            // The new terms add exactly 0 at weight 0, so the older doctrines score as
            // they did.
            let total = weights.weakness * weakness[i]
                + weights.depth * depth
                + weights.reach * reach
                + weights.persistence * persistence
                + weights.armor_safety * armor * armor_safety[i]
                + weights.fresh * fresh[i];
            Scores {
                sector,
                weakness: weakness[i],
                depth,
                reach,
                persistence,
                armor_safety: armor_safety[i],
                fresh: fresh[i],
                total,
            }
        })
        .collect()
}

/// The best candidate; when others are within `tie` of it, the rng picks among them (so the
/// axis depends on the seed). Equal totals: the lower sector ID first.
#[allow(clippy::cast_possible_truncation)] // at most a few hundred candidates
pub fn pick(scores: &[Scores], tie: Scalar, rng: &mut Rng) -> Option<SectorId> {
    let mut ranked: Vec<&Scores> = scores.iter().collect();
    ranked.sort_by(|a, b| b.total.total_cmp(&a.total).then(a.sector.cmp(&b.sector)));
    let best = ranked.first()?.total;
    let close = ranked.iter().take_while(|s| best - s.total < tie).count();
    let i = if close > 1 {
        rng.below(close as u32) as usize
    } else {
        0
    };
    Some(ranked[i].sector)
}

#[cfg(test)]
mod tests;
