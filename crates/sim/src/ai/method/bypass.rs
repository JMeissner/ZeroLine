//! *Armored thrust* (plan M17): a push (`ai::push`) on the target, all gathering together
//! (`Massing`, with armor: the tell is vehicles gathering at the road). At the launch, its
//! vehicles don't go into the target: they race past it to the sector behind it, the
//! deepest one they can reach through the target (`Bypassing`), while the infantry clears
//! the target. The counter: AT teams and dragon's teeth placed deep, not only at the front.
//!
//! Efforts: `[push, thrust]`. A vehicle is a squad that can't hold a house and doesn't lob
//! (an APC, a tank, a Humvee). The thrust's squads are held by name; it's over when they're
//! gone, its target is taken, or after `attack.max`. Then they're the push's again.

use crate::ai::effort::Effort;
use crate::ai::escort;
use crate::ai::method::Ending;
use crate::ai::push::{self, Push, Turn, zones};
use crate::ai::scoring::{self, Weighing};
use crate::ai::view::{CommanderView, OwnSquad};
use crate::ai::{Decision, Report};
use crate::content::DoctrineTuning;
use crate::core::ids::SectorId;
use crate::core::rng::Rng;
use crate::forces::SquadRef;
use crate::orders::Order;

/// What the method reads.
#[derive(Clone, Copy)]
pub struct Thrust<'a> {
    pub tuning: &'a DoctrineTuning,
    pub weighing: Weighing<'a>,
    pub ending: Ending,
}

impl Thrust<'_> {
    pub fn decide(
        self,
        efforts: &mut Vec<Effort>,
        view: &CommanderView<'_>,
        rng: &mut Rng,
        out: &mut Decision,
    ) {
        efforts.resize(2, Effort::Waiting);
        let all: Vec<OwnSquad> = escort::line(self.tuning, view);
        // The thrust first: is it over?
        if let Effort::Thrusting {
            target,
            since,
            squads,
            ..
        } = &efforts[1]
        {
            let left = all.iter().any(|s| squads.contains(&s.squad));
            let taken = view.sector(*target).holder == view.side();
            let late = view.clock().0.saturating_sub(since.0) >= self.tuning.push.attack_max.0;
            if !left || taken || late {
                efforts[1] = Effort::Waiting;
            }
        }
        let racing = efforts[1].squads();
        let main: Vec<OwnSquad> = all
            .iter()
            .copied()
            .filter(|s| !racing.contains(&s.squad))
            .collect();
        match &efforts[0] {
            Effort::Waiting if self.ending == Ending::Continue && !main.is_empty() => {
                efforts[0] = self.gather(view, &main, None, rng, out);
            }
            Effort::Pushing(p) => {
                let before = out.commands.len();
                match super::adapt::advance(self.tuning, self.weighing, *p, view, &main, &[], out) {
                    Turn::Goes(next) => {
                        let launched = matches!(p, Push::Gathering { .. })
                            && matches!(next, Push::Attacking { .. });
                        efforts[0] = Effort::Pushing(next);
                        if launched && efforts[1] == Effort::Waiting {
                            race(efforts, view, &main, before, out);
                        }
                    }
                    Turn::Over(over) => {
                        out.ends.push(over);
                        efforts[0] = match self.ending {
                            Ending::Continue if !main.is_empty() => {
                                self.gather(view, &main, over.current(), rng, out)
                            }
                            Ending::Continue | Ending::WindDown => Effort::Waiting,
                        };
                    }
                }
            }
            _ => {}
        }
        let racing = efforts[1].squads();
        if let Some(p) = efforts[0].push() {
            let (at, everyone) = p.standing();
            let squads: Vec<&OwnSquad> =
                all.iter().filter(|s| !racing.contains(&s.squad)).collect();
            zones::standing_orders(
                at,
                everyone,
                &squads,
                self.tuning.timing.staging_size,
                view,
                out,
            );
            zones::erase_unheld(&[at], view, out);
        }
        let targets: Vec<SectorId> = efforts[0].targets();
        super::call_in(self.tuning, self.weighing, &targets, view, out);
    }

    fn gather(
        self,
        view: &CommanderView<'_>,
        squads: &[OwnSquad],
        current: Option<SectorId>,
        rng: &mut Rng,
        out: &mut Decision,
    ) -> Effort {
        let scores = scoring::score_around(view, self.weighing, current, squads);
        let Some(target) = super::adapt::pick(self.tuning, &scores, current, rng, out) else {
            return Effort::Waiting;
        };
        match scoring::staging_place(view, target) {
            Some(staging) => Effort::Pushing(push::gather_on(view, squads, target, staging, out)),
            None => Effort::Waiting,
        }
    }
}

/// The launch just sent the push in (its commands from `from` on): its vehicles turn for
/// the sector behind the target instead (`Bypassing`), if they can reach one.
fn race(
    efforts: &mut [Effort],
    view: &CommanderView<'_>,
    main: &[OwnSquad],
    from: usize,
    out: &mut Decision,
) {
    let Some(Push::Attacking {
        target,
        staging,
        since,
        launched,
        reserve,
    }) = efforts[0].push()
    else {
        return;
    };
    let goal = view.rally_point(target);
    let vehicle = |unit| !view.unit(unit).garrison && !view.lobs(unit);
    let class = main
        .iter()
        .find(|s| vehicle(s.unit))
        .map(|s| view.unit(s.unit).movement);
    let Some(class) = class else { return };
    let Some(behind) = behind(view, target, class) else {
        return;
    };
    let to = view.rally_point(behind);
    let mut racing: Vec<SquadRef> = Vec::new();
    let mut soldiers = 0;
    for c in &mut out.commands[from..] {
        if let Order::Assault { squad, to: at } = &mut c.order
            && *at == goal
            && let Some(s) = main.iter().find(|s| s.squad == *squad)
            && vehicle(s.unit)
            && view.unit(s.unit).movement == class
        {
            *at = to;
            racing.push(*squad);
            soldiers += s.soldiers;
        }
    }
    if racing.is_empty() {
        return;
    }
    out.reports.push(Report::Bypassing { sector: behind });
    efforts[0] = Effort::Pushing(Push::Attacking {
        target,
        staging,
        since,
        launched: launched.saturating_sub(soldiers),
        reserve,
    });
    efforts[1] = Effort::Thrusting {
        target: behind,
        from: staging,
        since: view.clock(),
        squads: racing,
    };
}

/// The enemy's sector behind `target` that `class` can reach through it: bordering it over
/// a border `class` can cross, not bordering the commander's ground, the fewest steps from
/// the enemy's home (ties: the lower ID).
fn behind(
    view: &CommanderView<'_>,
    target: SectorId,
    class: crate::core::ids::MovementClassId,
) -> Option<SectorId> {
    let me = view.side();
    let candidates = scoring::candidates(view);
    let steps = scoring::steps_to_enemy_home(view);
    view.borders()
        .iter()
        .zip(view.crossable(class))
        .filter(|(_, crossable)| **crossable)
        .filter_map(|(b, _)| {
            if b.a == target {
                Some(b.b)
            } else if b.b == target {
                Some(b.a)
            } else {
                None
            }
        })
        .filter(|&s| view.sector(s).holder != me && !candidates.contains(&s))
        .min_by_key(|s| (steps[s.index()].unwrap_or(u32::MAX), *s))
}

#[cfg(test)]
mod tests;
