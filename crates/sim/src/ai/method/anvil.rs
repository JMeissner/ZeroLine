//! *Hammer and anvil* (plan M17): the hammer is a push (`ai::push`) on the best target;
//! the anvil, `anvil` of its squads, keeps the sector next to it under fire from a firing
//! line at that sector's edge and never goes in, so its defenders can't shift to the
//! target. The tell: an attack that doesn't move forward (`Fixing`). The counter: defend in
//! depth, and keep a reserve on the flank, not the front.
//!
//! Efforts: `[hammer, anvil]`. The anvil is chosen with the hammer's target: the best-scored
//! candidate bordering it. Its squads are line infantry with the longest reach, held by
//! name; they hold a zone on the firing line: out from the sector's staging place toward
//! its rally point by `standoff` × their reach. When the hammer's push is over the anvil
//! stands down, and both are chosen again from where the line now runs. Reports are true:
//! `Fixing` names the sector under fire, `Massing` and `Attacking` the hammer's target.

use crate::ai::effort::Effort;
use crate::ai::method::Ending;
use crate::ai::push::{self, Turn, zones};
use crate::ai::scoring::{self, Weighing};
use crate::ai::view::{CommanderView, OwnSquad};
use crate::ai::{Decision, Report};
use crate::content::DoctrineTuning;
use crate::core::ids::SectorId;
use crate::core::math::{Scalar, Vec2};
use crate::core::rng::Rng;
use crate::forces::SquadRef;

/// How many steps toward its staging place a firing line on ground the anvil can't stand on
/// moves, at most.
const SNAP_STEPS: u16 = 10;

/// What the method reads.
#[derive(Clone, Copy)]
pub struct Pin<'a> {
    pub tuning: &'a DoctrineTuning,
    pub weighing: Weighing<'a>,
    pub ending: Ending,
    /// The anvil's share of the squads.
    pub anvil: Scalar,
}

impl Pin<'_> {
    pub fn decide(
        self,
        efforts: &mut Vec<Effort>,
        view: &CommanderView<'_>,
        rng: &mut Rng,
        out: &mut Decision,
    ) {
        efforts.resize(2, Effort::Waiting);
        let all: Vec<OwnSquad> = view.own_squads().filter(|s| !s.shaken()).collect();
        let anvil = efforts[1].squads();
        let hammer: Vec<OwnSquad> = all
            .iter()
            .copied()
            .filter(|s| !anvil.contains(&s.squad))
            .collect();
        match &efforts[0] {
            Effort::Waiting if self.ending == Ending::Continue && all.len() >= 2 => {
                (efforts[0], efforts[1]) = self.start(view, &all, None, rng, out);
            }
            Effort::Pushing(p) => match push::advance(*p, self.tuning, view, &hammer, out) {
                Turn::Goes(p) => efforts[0] = Effort::Pushing(p),
                Turn::Over(over) => {
                    out.ends.push(over);
                    (efforts[0], efforts[1]) = match self.ending {
                        Ending::Continue if all.len() >= 2 => {
                            self.start(view, &all, over.current(), rng, out)
                        }
                        Ending::Continue | Ending::WindDown => (Effort::Waiting, Effort::Waiting),
                    };
                }
            },
            _ => {}
        }
        let size = self.tuning.timing.staging_size;
        let anvil = efforts[1].squads();
        let mut keep = Vec::new();
        if let Effort::Fixing { line, .. } = &efforts[1] {
            let squads: Vec<&OwnSquad> = all.iter().filter(|s| anvil.contains(&s.squad)).collect();
            zones::standing_orders(*line, true, &squads, size, view, out);
            keep.push(*line);
        }
        if let Some(p) = efforts[0].push() {
            let (at, everyone) = p.standing();
            let squads: Vec<&OwnSquad> = all.iter().filter(|s| !anvil.contains(&s.squad)).collect();
            zones::standing_orders(at, everyone, &squads, size, view, out);
            keep.push(at);
        }
        if !keep.is_empty() {
            zones::erase_unheld(&keep, view, out);
        }
        // The hammer's target first, then the anvil's: it keeps that line under fire too.
        let targets: Vec<SectorId> = efforts.iter().flat_map(Effort::targets).collect();
        super::bombard_first(self.tuning, &targets, view, out);
    }

    /// The hammer's gathering on the best target and the anvil on its best-scored neighbour
    /// (`Fixing`); without a neighbour, the hammer alone.
    fn start(
        self,
        view: &CommanderView<'_>,
        squads: &[OwnSquad],
        current: Option<SectorId>,
        rng: &mut Rng,
        out: &mut Decision,
    ) -> (Effort, Effort) {
        let scores = scoring::score(view, self.weighing, current);
        let Some(target) = scoring::pick(&scores, self.tuning.target.tie, rng) else {
            return (Effort::Waiting, Effort::Waiting);
        };
        let Some(staging) = scoring::staging_place(view, target) else {
            return (Effort::Waiting, Effort::Waiting);
        };
        let neighbour = scores
            .iter()
            .filter(|s| s.sector != target && borders(view, s.sector, target))
            .max_by(|a, b| a.total.total_cmp(&b.total).then(b.sector.cmp(&a.sector)))
            .map(|s| s.sector);
        let anvil = neighbour.and_then(|n| self.anvil(view, squads, n, out));
        let anvil_squads = anvil.as_ref().map_or_else(Vec::new, Effort::squads);
        let hammer: Vec<OwnSquad> = squads
            .iter()
            .copied()
            .filter(|s| !anvil_squads.contains(&s.squad))
            .collect();
        let hammer = Effort::Pushing(push::gather_on(view, &hammer, target, staging, out));
        (hammer, anvil.unwrap_or(Effort::Waiting))
    }

    /// The anvil on `sector`: its share of line infantry, the longest reach first, and the
    /// firing line they hold. `None` without such squads or a line.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    #[allow(clippy::cast_sign_loss)] // a share of a small count
    fn anvil(
        self,
        view: &CommanderView<'_>,
        squads: &[OwnSquad],
        sector: SectorId,
        out: &mut Decision,
    ) -> Option<Effort> {
        let mut line: Vec<&OwnSquad> = squads
            .iter()
            .filter(|s| view.unit(s.unit).garrison && !view.lobs(s.unit))
            .collect();
        line.sort_by(|a, b| {
            view.weapon_range(b.unit)
                .total_cmp(&view.weapon_range(a.unit))
                .then(a.squad.index.cmp(&b.squad.index))
        });
        let count = ((self.anvil * squads.len() as Scalar).round() as usize)
            .clamp(1, squads.len() - 1)
            .min(line.len());
        if count == 0 {
            return None;
        }
        let chosen: Vec<&OwnSquad> = line[..count].to_vec();
        let reach = chosen
            .iter()
            .map(|s| view.weapon_range(s.unit))
            .fold(Scalar::INFINITY, Scalar::min);
        let from = scoring::staging_place(view, sector)?;
        let at = firing_line(
            view,
            chosen[0],
            from,
            view.rally_point(sector),
            self.tuning.push.fire_support.standoff * reach,
        );
        out.reports.push(Report::Fixing { sector });
        Some(Effort::Fixing {
            target: sector,
            line: at,
            since: view.clock(),
            squads: chosen.iter().map(|s| s.squad).collect::<Vec<SquadRef>>(),
        })
    }
}

/// Whether sectors `a` and `b` share a border.
fn borders(view: &CommanderView<'_>, a: SectorId, b: SectorId) -> bool {
    view.borders()
        .iter()
        .any(|x| (x.a == a && x.b == b) || (x.a == b && x.b == a))
}

/// The point `distance` out from `from` toward `goal` (or `goal` itself when that's nearer),
/// moved back toward `from` until `squad` can stand there.
fn firing_line(
    view: &CommanderView<'_>,
    squad: &OwnSquad,
    from: Vec2,
    goal: Vec2,
    distance: Scalar,
) -> Vec2 {
    let toward = goal - from;
    let length = toward.length();
    if length <= 0.0 {
        return from;
    }
    let at = from + toward * (distance.min(length) / length);
    let class = view.unit(squad.unit).movement;
    (0..=SNAP_STEPS)
        .map(|k| at.lerp(from, Scalar::from(k) / Scalar::from(SNAP_STEPS)))
        .find(|&p| view.passable(class, p))
        .unwrap_or(from)
}

#[cfg(test)]
mod tests;
