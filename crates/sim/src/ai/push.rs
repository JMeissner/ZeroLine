//! A push (plan M8, Decision 7): the state machine every doctrine's main effort runs.
//!
//! **Gathering** every squad of the push in the staging zone opposite the target (reported
//! as `Massing` by the doctrine that picked it), until enough stand there after
//! `staging.min`, or `staging.max` regardless; **Attacking**: all but the reserve assault
//! the target's rally point (`Attacking`); the reserve, the line infantry nearest the zone's
//! center, follows when the target's capture reaches `commit.capture` (`ReserveCommitted`).
//! The push is **over** when the target falls, when it's spent (its soldiers left, shaken or
//! not, below `spent` of those launched, or `attack.max` without taking it: `Regrouping`),
//! when the target is cut off (no longer a candidate), or when a gathering has nobody left.
//! What comes next is the doctrine's to decide.
//!
//! A unit goes only to a target its movement class can cross into (armor not over a ford);
//! otherwise it waits in the staging zone. Squads whose weapon lobs (a mortar, a rocket
//! truck) don't go in: from the launch they fire in support from behind (`support`).

use crate::ai::scoring;
use crate::ai::view::{CommanderView, OwnSquad};
use crate::ai::{Decision, Intel, Report, Reserve};
use crate::content::DoctrineTuning;
use crate::core::clock::Tick;
use crate::core::ids::SectorId;
use crate::core::math::{Scalar, Vec2};
use crate::forces::{SquadOrder, SquadRef};
use crate::orders::{Command, Order};

/// One push.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Push {
    /// Every squad walks to the staging zone at `staging`, opposite `target`; `armor`: with
    /// vehicles that can go in.
    Gathering {
        target: SectorId,
        staging: Vec2,
        since: Tick,
        armor: bool,
        /// Whether it has shifted from another target already (an adaptive doctrine shifts
        /// once a push).
        resolve: Resolve,
    },
    /// A showy share went in at `sent`; the rest wait in the zone for the enemy's guns to
    /// fire on it, to launch while they reload (*Cooldown hunter*, `push::bait`).
    Baiting {
        target: SectorId,
        staging: Vec2,
        sent: Tick,
        armor: bool,
    },
    /// The push goes in; the reserve waits in the staging zone until it's committed.
    Attacking {
        target: SectorId,
        staging: Vec2,
        since: Tick,
        /// Soldiers sent in (the first wave of the push, and the reserve once committed).
        launched: u32,
        reserve: Reserve,
    },
}

impl Push {
    pub fn target(self) -> SectorId {
        match self {
            Push::Gathering { target, .. }
            | Push::Baiting { target, .. }
            | Push::Attacking { target, .. } => target,
        }
    }

    pub fn staging(self) -> Vec2 {
        match self {
            Push::Gathering { staging, .. }
            | Push::Baiting { staging, .. }
            | Push::Attacking { staging, .. } => staging,
        }
    }

    /// Where its squads stand by: the staging zone, and whether every squad goes there (a
    /// gathering) or only those that just arrived (an attack).
    pub fn standing(self) -> (Vec2, bool) {
        match self {
            Push::Gathering { staging, .. } => (staging, true),
            // The bait isn't called back.
            Push::Baiting { staging, .. } | Push::Attacking { staging, .. } => (staging, false),
        }
    }

    /// What the defender knows of it (the snapshot's intel).
    pub fn intel(self) -> Intel {
        match self {
            Push::Gathering {
                target,
                staging,
                armor,
                ..
            }
            | Push::Baiting {
                target,
                staging,
                armor,
                ..
            } => Intel::Massing {
                sector: target,
                at: staging,
                armor,
            },
            Push::Attacking {
                target,
                staging,
                reserve,
                ..
            } => Intel::Attacking {
                sector: target,
                from: staging,
                reserve,
            },
        }
    }
}

/// What a gathering or an attack did this decision.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Turn {
    /// It goes on, as this (launched or with its reserve committed, if it was due).
    Goes(Push),
    /// It's over; the doctrine picks what comes next.
    Over(Over),
}

/// Why a push is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    /// A gathering with nobody left to push with.
    Empty { target: SectorId },
    /// The target is no longer a candidate (cut off, or already taken by another push).
    Cut { target: SectorId },
    /// The target is taken: the next gathering stages from the taken ground.
    Taken,
    /// Too few soldiers left, or too long without taking it (reported `Regrouping`).
    Spent { target: SectorId },
}

impl Over {
    /// The target the push was on, unless it's taken (a doctrine's persistence term).
    pub fn current(self) -> Option<SectorId> {
        match self {
            Over::Empty { target } | Over::Cut { target } | Over::Spent { target } => Some(target),
            Over::Taken => None,
        }
    }
}

/// The next turn of a gathering or attacking `push` with its `squads` (none shaken): the
/// launch when it's due, the reserve's commitment, or why it's over.
pub fn advance(
    push: Push,
    tuning: &DoctrineTuning,
    view: &CommanderView<'_>,
    squads: &[OwnSquad],
    out: &mut Decision,
) -> Turn {
    let now = view.clock();
    match push {
        Push::Gathering { target, .. } if squads.is_empty() => Turn::Over(Over::Empty { target }),
        Push::Gathering { target, .. } if !scoring::candidates(view).contains(&target) => {
            Turn::Over(Over::Cut { target })
        }
        Push::Gathering {
            target,
            staging,
            armor,
            ..
        } => {
            let Some(here) = gathered(push, tuning, view, squads) else {
                return Turn::Goes(push);
            };
            if let Some(b) = tuning.timing.bait
                && let Some(baiting) = bait::send(b, view, &here, target, staging, armor, out)
            {
                return Turn::Goes(baiting);
            }
            go(push, tuning, view, squads, &here, out)
        }
        Push::Baiting { target, .. } if squads.is_empty() => Turn::Over(Over::Empty { target }),
        Push::Baiting { target, .. } if !scoring::candidates(view).contains(&target) => {
            Turn::Over(Over::Cut { target })
        }
        Push::Baiting { staging, sent, .. } => {
            let wait = tuning.timing.bait.map_or(0, |b| b.wait.0);
            if !bait::drawn(view, sent) && now.0.saturating_sub(sent.0) < wait {
                return Turn::Goes(push);
            }
            let size = tuning.timing.staging_size;
            let mut here: Vec<&OwnSquad> = squads
                .iter()
                .filter(|s| zones::in_zone(staging, s.centroid, size))
                .collect();
            if here.is_empty() {
                here = squads.iter().collect();
            }
            go(push, tuning, view, squads, &here, out)
        }
        Push::Attacking { target, .. } if view.sector(target).holder == view.side() => {
            Turn::Over(Over::Taken)
        }
        Push::Attacking { target, .. } if !scoring::candidates(view).contains(&target) => {
            Turn::Over(Over::Cut { target })
        }
        Push::Attacking {
            target,
            staging,
            since,
            launched,
            reserve,
        } => {
            let goal = view.rally_point(target);
            // Shaken squads count: they rally and go back to the push.
            let fighting: u32 = view
                .own_squads()
                .filter(|s| s.order == SquadOrder::Assault { to: goal })
                .map(|s| s.soldiers)
                .sum();
            #[allow(clippy::cast_precision_loss)] // soldier counts are small
            let spent = (fighting as Scalar) < tuning.push.spent * launched as Scalar
                || now.0.saturating_sub(since.0) >= tuning.push.attack_max.0;
            if spent {
                out.reports.push(Report::Regrouping { sector: target });
                return Turn::Over(Over::Spent { target });
            }
            support::orders(tuning, view, squads, target, staging, out);
            let commit = reserve == Reserve::Held
                && view.sector(target).capture >= tuning.push.commit_capture;
            if !commit {
                return Turn::Goes(push);
            }
            let zone = zones::zone_at(view, staging);
            let mut followed = 0;
            for s in squads {
                let held = zone.is_some_and(|z| s.order.zone() == Some(z.zone));
                if held && scoring::reaches(view, view.unit(s.unit).movement, target) {
                    out.commands.push(assault(s.squad, goal));
                    followed += s.soldiers;
                }
            }
            out.reports
                .push(Report::ReserveCommitted { sector: target });
            Turn::Goes(Push::Attacking {
                target,
                staging,
                since,
                launched: launched + followed,
                reserve: Reserve::Committed,
            })
        }
    }
}

/// The squads of a gathering standing in its zone, once it's due to launch: `staging.min`
/// has passed and `launch` of its `squads` stand there, or `staging.max` has passed (then,
/// if nobody made it, every squad from where it is). `None` while it isn't due.
pub fn gathered<'s>(
    push: Push,
    tuning: &DoctrineTuning,
    view: &CommanderView<'_>,
    squads: &'s [OwnSquad],
) -> Option<Vec<&'s OwnSquad>> {
    let Push::Gathering { staging, since, .. } = push else {
        return None;
    };
    let timing = &tuning.timing;
    let elapsed = view.clock().0.saturating_sub(since.0);
    let mut here: Vec<&OwnSquad> = squads
        .iter()
        .filter(|s| zones::in_zone(staging, s.centroid, timing.staging_size))
        .collect();
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    #[allow(clippy::cast_sign_loss)] // a share of a small count
    let needed = (timing.launch * squads.len() as Scalar).ceil() as usize;
    let late = elapsed >= timing.staging_max.0;
    let due = (elapsed >= timing.staging_min.0 && here.len() >= needed.max(1)) || late;
    if !due {
        return None;
    }
    if here.is_empty() {
        // Late, and nobody made it to the zone: the push goes from where it is.
        here = squads.iter().collect();
    }
    Some(here)
}

/// The launch of `push` with the squads `here`, and its fire support; it goes on gathering
/// when none of them can go.
pub fn go(
    push: Push,
    tuning: &DoctrineTuning,
    view: &CommanderView<'_>,
    squads: &[OwnSquad],
    here: &[&OwnSquad],
    out: &mut Decision,
) -> Turn {
    let (target, staging) = (push.target(), push.staging());
    match launch(tuning, view, here, target, staging, out) {
        Some(launched) => {
            support::orders(tuning, view, squads, target, staging, out);
            Turn::Goes(launched)
        }
        None => Turn::Goes(push),
    }
}

/// A gathering on `target` from `staging`, starting now, reported as `Massing`. `armor`:
/// whether any of `squads` is armor that can go in.
pub fn gather_on(
    view: &CommanderView<'_>,
    squads: &[OwnSquad],
    target: SectorId,
    staging: Vec2,
    out: &mut Decision,
) -> Push {
    let armor = squads.iter().any(|s| {
        let unit = view.unit(s.unit);
        unit.armored() && scoring::reaches(view, unit.movement, target)
    });
    out.reports.push(Report::Massing {
        sector: target,
        at: staging,
        armor,
    });
    Push::Gathering {
        target,
        staging,
        since: view.clock(),
        armor,
        resolve: Resolve::Firm,
    }
}

/// Whether a gathering has shifted from another target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolve {
    Firm,
    Shifted,
}

/// Sends all but the reserve of the squads `here` (those in the zone) in, reporting
/// `Attacking`. `None` when none of them can go (they keep gathering).
fn launch(
    tuning: &DoctrineTuning,
    view: &CommanderView<'_>,
    here: &[&OwnSquad],
    target: SectorId,
    staging: Vec2,
    out: &mut Decision,
) -> Option<Push> {
    let (mut can, cannot): (Vec<&OwnSquad>, Vec<&OwnSquad>) = here
        .iter()
        .copied()
        .filter(|s| !support::supports(view, s))
        .partition(|s| scoring::reaches(view, view.unit(s.unit).movement, target));
    if can.is_empty() {
        return None;
    }
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    #[allow(clippy::cast_sign_loss)] // a share of a small count
    let reserve = ((tuning.push.reserve * here.len() as Scalar).round() as usize)
        .saturating_sub(cannot.len());
    // The reserve: line infantry (squads that can hold a house, the longest reach) nearest
    // the center; vehicles and short-range assault squads go first.
    can.sort_by(|a, b| {
        let (ua, ub) = (view.unit(a.unit), view.unit(b.unit));
        ub.garrison
            .cmp(&ua.garrison)
            .then(
                view.weapon_range(b.unit)
                    .total_cmp(&view.weapon_range(a.unit)),
            )
            .then(
                (a.centroid - staging)
                    .length_squared()
                    .total_cmp(&(b.centroid - staging).length_squared()),
            )
    });
    let held = can
        .iter()
        .take(reserve)
        .filter(|s| view.unit(s.unit).garrison)
        .count()
        .min(can.len() - 1);
    let goal = view.rally_point(target);
    let mut launched = 0;
    for s in &can[held..] {
        out.commands.push(assault(s.squad, goal));
        launched += s.soldiers;
    }
    out.reports.push(Report::Attacking { sector: target });
    Some(Push::Attacking {
        target,
        staging,
        since: view.clock(),
        launched,
        reserve: Reserve::Held,
    })
}

pub fn assault(squad: SquadRef, to: Vec2) -> Command {
    Command::new(Order::Assault { squad, to })
}

pub mod bait;
pub mod bombard;
pub mod support;
pub mod zones;
