//! *Siege* (plan M17): a push gathers as usual (`Massing`), but when it's due it doesn't go
//! in: its squads move up to a firing line and hold it (`Sieging`), out from the staging
//! place toward the target by `push.fireSupport.standoff` × their shortest reach, while the
//! bombardment works the target. They go in (`Attacking`, with the reserve as any push's)
//! once the enemy seen in the target is down to `cracked` of the most seen there since the
//! siege began, or at once if they stand on the line and have seen nobody, or after `max`.
//! The tell: a long, patient bombardment from a line that doesn't move. The counter: depth,
//! and units out of the shelling until the assault comes.

use crate::ai::effort::Effort;
use crate::ai::escort;
use crate::ai::method::Ending;
use crate::ai::push::{self, Over, Push, Turn, zones};
use crate::ai::scoring::{self, Weighing};
use crate::ai::view::{CommanderView, OwnSquad};
use crate::ai::{Decision, Report};
use crate::content::DoctrineTuning;
use crate::core::clock::Duration;
use crate::core::ids::SectorId;
use crate::core::math::Scalar;
use crate::core::rng::Rng;

/// What the method reads.
#[derive(Clone, Copy)]
pub struct Siege<'a> {
    pub tuning: &'a DoctrineTuning,
    pub weighing: Weighing<'a>,
    pub ending: Ending,
    pub cracked: Scalar,
    pub max: Duration,
}

impl Siege<'_> {
    pub fn decide(
        self,
        efforts: &mut Vec<Effort>,
        view: &CommanderView<'_>,
        rng: &mut Rng,
        out: &mut Decision,
    ) {
        efforts.resize(1, Effort::Waiting);
        let all: Vec<OwnSquad> = escort::line(self.tuning, view);
        efforts[0] = match &efforts[0] {
            Effort::Waiting if self.ending == Ending::Continue && !all.is_empty() => {
                self.gather(view, &all, None, rng, out)
            }
            Effort::Pushing(p @ Push::Gathering { .. }) => {
                match push::gathered(*p, self.tuning, view, &all) {
                    Some(here) if scoring::candidates(view).contains(&p.target()) => {
                        self.besiege(*p, view, &here, out)
                    }
                    _ => self.push_on(*p, view, &all, rng, out),
                }
            }
            Effort::Pushing(p) => self.push_on(*p, view, &all, rng, out),
            Effort::Sieging {
                target,
                line,
                since,
                seen,
            } => self.siege(*target, *line, *since, *seen, view, &all, rng, out),
            other => other.clone(),
        };
        let size = self.tuning.timing.staging_size;
        let everyone: Vec<&OwnSquad> = all.iter().collect();
        let at = match &efforts[0] {
            Effort::Pushing(p) => {
                let (at, all_in) = p.standing();
                zones::standing_orders(at, all_in, &everyone, size, view, out);
                Some(at)
            }
            Effort::Sieging { line, .. } => {
                zones::standing_orders(*line, true, &everyone, size, view, out);
                Some(*line)
            }
            _ => None,
        };
        if let Some(at) = at {
            zones::erase_unheld(&[at], view, out);
        }
        super::call_in(self.tuning, self.weighing, &efforts[0].targets(), view, out);
    }

    /// The push goes on as any push (the attack after the siege).
    fn push_on(
        self,
        p: Push,
        view: &CommanderView<'_>,
        squads: &[OwnSquad],
        rng: &mut Rng,
        out: &mut Decision,
    ) -> Effort {
        match super::adapt::advance(self.tuning, self.weighing, p, view, squads, &[], out) {
            Turn::Goes(p) => Effort::Pushing(p),
            Turn::Over(over) => self.over(over, view, squads, rng, out),
        }
    }

    fn over(
        self,
        over: Over,
        view: &CommanderView<'_>,
        squads: &[OwnSquad],
        rng: &mut Rng,
        out: &mut Decision,
    ) -> Effort {
        out.ends.push(over);
        match self.ending {
            Ending::Continue if !squads.is_empty() => {
                self.gather(view, squads, over.current(), rng, out)
            }
            Ending::Continue | Ending::WindDown => Effort::Waiting,
        }
    }

    fn gather(
        self,
        view: &CommanderView<'_>,
        squads: &[OwnSquad],
        current: Option<SectorId>,
        rng: &mut Rng,
        out: &mut Decision,
    ) -> Effort {
        let scores = scoring::score(view, self.weighing, current);
        let Some(target) = super::adapt::pick(self.tuning, &scores, current, rng, out) else {
            return Effort::Waiting;
        };
        match scoring::staging_place(view, target) {
            Some(at) => Effort::Pushing(push::gather_on(view, squads, target, at, out)),
            None => Effort::Waiting,
        }
    }

    /// The gathering is due: up to the firing line instead (`Sieging`).
    fn besiege(
        self,
        p: Push,
        view: &CommanderView<'_>,
        here: &[&OwnSquad],
        out: &mut Decision,
    ) -> Effort {
        let target = p.target();
        let reach = here
            .iter()
            .filter(|s| !view.lobs(s.unit))
            .map(|s| view.weapon_range(s.unit))
            .fold(Scalar::INFINITY, Scalar::min);
        let line = match here.first() {
            Some(first) if reach.is_finite() => super::firing_line(
                view,
                first,
                p.staging(),
                view.rally_point(target),
                self.tuning.push.fire_support.standoff * reach,
            ),
            _ => p.staging(),
        };
        out.reports.push(Report::Sieging { sector: target });
        Effort::Sieging {
            target,
            line,
            since: view.clock(),
            seen: self.seen(view, target),
        }
    }

    /// The siege holds until the target has cracked or `max` has passed, then goes in from
    /// the line; a target cut off ends it.
    #[allow(clippy::too_many_arguments)]
    fn siege(
        self,
        target: SectorId,
        line: crate::core::math::Vec2,
        since: crate::core::clock::Tick,
        seen: u16,
        view: &CommanderView<'_>,
        squads: &[OwnSquad],
        rng: &mut Rng,
        out: &mut Decision,
    ) -> Effort {
        if squads.is_empty() {
            return self.over(Over::Empty { target }, view, squads, rng, out);
        }
        if !scoring::candidates(view).contains(&target) {
            return self.over(Over::Cut { target }, view, squads, rng, out);
        }
        let now = self.seen(view, target);
        let seen = seen.max(now);
        let size = self.tuning.timing.staging_size;
        let mut here: Vec<&OwnSquad> = squads
            .iter()
            .filter(|s| zones::in_zone(line, s.centroid, size))
            .collect();
        let cracked = seen > 0 && Scalar::from(now) <= self.cracked * Scalar::from(seen);
        let empty = seen == 0 && !here.is_empty();
        let late = view.clock().0.saturating_sub(since.0) >= self.max.0;
        if !cracked && !empty && !late {
            return Effort::Sieging {
                target,
                line,
                since,
                seen,
            };
        }
        if here.is_empty() {
            here = squads.iter().collect();
        }
        // The line is where the attack goes from, and where the reserve waits.
        let from = Push::Gathering {
            target,
            staging: line,
            since,
            armor: false,
            resolve: push::Resolve::Firm,
        };
        match push::go(from, self.tuning, view, squads, &here, out) {
            Turn::Goes(p @ Push::Attacking { .. }) => Effort::Pushing(p),
            _ => Effort::Sieging {
                target,
                line,
                since,
                seen,
            },
        }
    }

    /// The enemy it remembers in `target`.
    fn seen(self, view: &CommanderView<'_>, target: SectorId) -> u16 {
        let memory = self.weighing.targeting.memory;
        self.weighing
            .picture
            .remembered(target, view.clock(), memory)
    }
}

#[cfg(test)]
mod tests;
