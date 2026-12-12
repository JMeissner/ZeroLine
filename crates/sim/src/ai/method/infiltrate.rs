//! *Infiltrator* (plan M17): never a massed push. Its squads go in small groups of `squads`,
//! up to `groups` at once, each through cover (forest, houses, rubble) in a sector it could
//! attack toward the sector behind it, careful (`Advance`: they stop to fight on contact).
//! Each group is reported as it sets off, by the sector it slips through, never its goal
//! (`Infiltrating`). The tell: small groups everywhere, no massing. The counter: depth and
//! patrols; a line at the front doesn't stop it.
//!
//! A group's way: first to the cover in its `through` sector nearest the line from where it
//! sets off to its target's rally point, then on to the rally point. It's done when its
//! squads are gone (a setback) or its target is taken. Squads not in a group wait where
//! they are for the next; those that lob never go. Paratroopers it calls in (`support.drop`)
//! come down behind a sector its groups slip through: each squad of them is a group of its
//! own, already at its target (plan M23).

use crate::ai::effort::{Effort, Infiltration, Leg};
use crate::ai::escort;
use crate::ai::method::Ending;
use crate::ai::push::Over;
use crate::ai::scoring::{self, Weighing};
use crate::ai::view::{CommanderView, OwnSquad};
use crate::ai::{Decision, Report};
use crate::content::DoctrineTuning;
use crate::core::ids::{MovementClassId, SectorId};
use crate::core::math::{Scalar, Vec2};
use crate::core::rng::Rng;
use crate::forces::SquadRef;
use crate::orders::{Command, Order};

/// How near its cover a group's middle must be to go on, m.
const ARRIVED: Scalar = 20.0;
/// How far around the middle of its way a group looks for cover, m, and how finely.
const LOOK: Scalar = 160.0;
const STEP: Scalar = 8.0;

/// What the method reads.
#[derive(Clone, Copy)]
pub struct Infiltrate<'a> {
    pub tuning: &'a DoctrineTuning,
    pub weighing: Weighing<'a>,
    pub ending: Ending,
    pub squads: usize,
    pub groups: usize,
}

impl Infiltrate<'_> {
    pub fn decide(
        self,
        efforts: &mut Vec<Effort>,
        view: &CommanderView<'_>,
        rng: &mut Rng,
        out: &mut Decision,
    ) {
        efforts.resize(1, Effort::Waiting);
        let all: Vec<OwnSquad> = escort::line(self.tuning, view);
        let mut groups = match &efforts[0] {
            Effort::Infiltrating { groups } => groups.clone(),
            _ => Vec::new(),
        };
        // Done: gone, or there.
        groups.retain(|g| {
            let left = all.iter().any(|s| g.squads.contains(&s.squad));
            let taken = view.sector(g.target).holder == view.side();
            if !left {
                out.ends.push(Over::Spent { target: g.target });
            } else if taken {
                out.ends.push(Over::Taken);
            }
            left && !taken
        });
        // On from cover.
        for g in &mut groups {
            let mine: Vec<&OwnSquad> = all.iter().filter(|s| g.squads.contains(&s.squad)).collect();
            if g.leg == Leg::Via && middle(&mine).is_some_and(|m| (m - g.via).length() <= ARRIVED) {
                g.leg = Leg::Goal;
                let goal = view.rally_point(g.target);
                for s in mine {
                    out.commands.push(advance(s.squad, goal));
                }
            }
        }
        // New groups from those waiting.
        let busy: Vec<SquadRef> = groups
            .iter()
            .flat_map(|g| g.squads.iter().copied())
            .collect();
        let mut idle: Vec<OwnSquad> = all
            .iter()
            .copied()
            .filter(|s| !busy.contains(&s.squad) && !view.lobs(s.unit))
            .collect();
        idle.retain(|s| match landed(view, s) {
            Some(group) => {
                out.commands.push(advance(s.squad, group.via));
                groups.push(group);
                false
            }
            None => true,
        });
        while self.ending == Ending::Continue
            && groups.len() < self.groups
            && idle.len() >= self.squads
        {
            let Some(group) = self.send(view, &mut idle, &groups, rng, out) else {
                break;
            };
            groups.push(group);
        }
        // What it calls in supports its groups' ways in; before there are any, every one.
        let candidates = scoring::candidates(view);
        let mut ways: Vec<SectorId> = groups.iter().map(|g| g.through).collect();
        ways.retain(|s| candidates.contains(s));
        if ways.is_empty() {
            ways = candidates;
        }
        super::call_in(self.tuning, self.weighing, &ways, view, out);
        efforts[0] = if groups.is_empty() {
            Effort::Waiting
        } else {
            Effort::Infiltrating { groups }
        };
    }

    /// The next group, from `idle` (taking its squads out): the squads nearest the first
    /// waiting one, through the best candidate no other group slips through (any, once each
    /// has one) toward the sector behind it, by its cover (`Infiltrating`).
    fn send(
        self,
        view: &CommanderView<'_>,
        idle: &mut Vec<OwnSquad>,
        groups: &[Infiltration],
        rng: &mut Rng,
        out: &mut Decision,
    ) -> Option<Infiltration> {
        let lead = idle.first()?.centroid;
        idle.sort_by(|a, b| {
            (a.centroid - lead)
                .length_squared()
                .total_cmp(&(b.centroid - lead).length_squared())
                .then(a.squad.index.cmp(&b.squad.index))
        });
        let mine: Vec<OwnSquad> = idle[..self.squads].to_vec();
        let used: Vec<SectorId> = groups.iter().map(|g| g.through).collect();
        let mut scores = scoring::score_around(view, self.weighing, None, &mine);
        if scores.iter().any(|s| !used.contains(&s.sector)) {
            scores.retain(|s| !used.contains(&s.sector));
        }
        let through = scoring::pick(&scores, self.tuning.target.tie, rng)?;
        let target = scoring::behind(view, through).unwrap_or(through);
        let from = middle(&mine.iter().collect::<Vec<_>>())?;
        let goal = view.rally_point(target);
        let class = view.unit(mine[0].unit).movement;
        let via =
            cover(view, class, through, from, goal).unwrap_or_else(|| view.rally_point(through));
        idle.drain(..self.squads);
        for s in &mine {
            out.commands.push(advance(s.squad, via));
        }
        out.reports.push(Report::Infiltrating { through });
        Some(Infiltration {
            target,
            through,
            via,
            squads: mine.iter().map(|s| s.squad).collect(),
            leg: Leg::Via,
        })
    }
}

/// The group of a squad that came down behind the line: it stands in an enemy sector the
/// commander couldn't attack.
fn landed(view: &CommanderView<'_>, s: &OwnSquad) -> Option<Infiltration> {
    let sector = view.sector_at(s.centroid);
    let behind =
        view.sector(sector).holder != view.side() && !scoring::candidates(view).contains(&sector);
    behind.then(|| Infiltration {
        target: sector,
        through: sector,
        via: view.rally_point(sector),
        squads: vec![s.squad],
        leg: Leg::Goal,
    })
}

fn advance(squad: SquadRef, to: Vec2) -> Command {
    Command::new(Order::Advance { squad, to })
}

/// The mean centroid of `squads`, if any.
#[allow(clippy::cast_precision_loss)] // a few squads
fn middle(squads: &[&OwnSquad]) -> Option<Vec2> {
    if squads.is_empty() {
        return None;
    }
    let sum = squads.iter().fold(Vec2::ZERO, |s, q| s + q.centroid);
    Some(sum / squads.len() as Scalar)
}

/// The point in cover in `sector` that `class` can stand on nearest the line from `from` to
/// `goal`, looked for around the middle of that line (ties: the first found, row by row).
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
#[allow(clippy::cast_sign_loss)] // a small, positive count
fn cover(
    view: &CommanderView<'_>,
    class: MovementClassId,
    sector: SectorId,
    from: Vec2,
    goal: Vec2,
) -> Option<Vec2> {
    let rally = view.rally_point(sector);
    let around = from.lerp(goal, 0.5).lerp(rally, 0.5);
    let n = (2.0 * LOOK / STEP) as u32;
    let mut best: Option<(Scalar, Vec2)> = None;
    for y in 0..=n {
        for x in 0..=n {
            let p = Vec2 {
                x: around.x - LOOK + x as Scalar * STEP,
                y: around.y - LOOK + y as Scalar * STEP,
            };
            if view.sector_at(p) != sector || !view.cover(p) || !view.passable(class, p) {
                continue;
            }
            let d = to_line(p, from, goal);
            if best.is_none_or(|(b, _)| d < b) {
                best = Some((d, p));
            }
        }
    }
    best.map(|(_, p)| p)
}

/// The distance from `p` to the segment `a`–`b`.
fn to_line(p: Vec2, a: Vec2, b: Vec2) -> Scalar {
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
