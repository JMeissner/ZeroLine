//! Wiring bridges (plan M10, Decision 4). `wire` is the only writer of the charges: each
//! side's work on each bridge, in soldier-ticks. A bridge is wired once its side's work
//! reaches the content's `wire.work` (derived, never stored); `orders` then accepts a
//! `blow`, which `map::demolish` carries out.
//!
//! Each tick of the assault, each soldier of a squad ordered to wire a standing bridge adds
//! one tick of work if he stands within `reach` of it and isn't pinned, and his squad isn't
//! falling back or routed. Work never decays: a half-wired bridge stays half-wired, and
//! the next squad picks up where the last stopped.

use crate::content::{Content, WireRules};
use crate::core::clock::Duration;
use crate::core::events::EventQueue;
use crate::core::ids::DestructibleId;
use crate::core::math::Scalar;
use crate::forces::{Agents, PerSide, Rosters, Side, SquadOrder, Squads};
use crate::map::{DestructibleState, Map};
use crate::mission::Phase;
use crate::output::PresentationEvent;

/// Each side's work on each destructible (0 for buildings), by destructible index.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Charges {
    work: PerSide<Vec<Duration>>,
}

impl Charges {
    /// No work on any of `map`'s destructibles.
    pub fn new(map: &Map) -> Charges {
        let none = vec![Duration(0); map.destructibles().len()];
        Charges {
            work: PerSide {
                defender: none.clone(),
                attacker: none,
            },
        }
    }

    /// `side`'s work on `bridge`, in soldier-ticks.
    pub fn work(&self, side: Side, bridge: DestructibleId) -> Duration {
        self.work
            .of(side)
            .get(bridge.index())
            .copied()
            .unwrap_or_default()
    }

    /// Whether `side` has wired `bridge`.
    pub fn wired(&self, side: Side, bridge: DestructibleId, rules: &WireRules) -> bool {
        self.work(side, bridge) >= rules.work
    }

    /// How far `side` is to wiring `bridge`, 0–1.
    #[allow(clippy::cast_precision_loss)] // work is far below 2^24 ticks
    pub fn progress(&self, side: Side, bridge: DestructibleId, rules: &WireRules) -> Scalar {
        (self.work(side, bridge).0 as Scalar / rules.work.0.max(1) as Scalar).min(1.0)
    }

    /// Every side's work, by destructible (for the hash).
    pub fn all(&self) -> impl Iterator<Item = (Side, &[Duration])> {
        Side::BOTH
            .into_iter()
            .map(|side| (side, self.work.of(side).as_slice()))
    }

    /// Sets `side`'s work on `bridge` by hand (tests).
    #[cfg(test)]
    pub fn set(&mut self, side: Side, bridge: DestructibleId, work: Duration) {
        self.work.of_mut(side)[bridge.index()] = work;
    }
}

/// What `wire` reads.
pub struct Reads<'a> {
    pub squads: &'a Squads,
    pub rosters: &'a Rosters,
    pub agents: &'a Agents,
    pub map: &'a Map,
    pub content: &'a Content,
    pub phase: Phase,
}

/// Adds this tick's work, in squad store order, and pushes `Wired` the tick a side's work
/// on a bridge reaches `wire.work`. Nothing outside the assault.
pub fn wire(charges: &mut Charges, r: &Reads<'_>, out: &mut EventQueue<PresentationEvent>) {
    if !matches!(r.phase, Phase::Assault { .. }) {
        return;
    }
    let combat = r.content.combat();
    let rules = combat.wire;
    for (id, squad) in r.squads.iter() {
        let SquadOrder::Wire { bridge } = squad.order else {
            continue;
        };
        let standing = r
            .map
            .find_destructible(bridge)
            .is_some_and(|d| d.state != DestructibleState::Destroyed);
        if !standing || squad.state.shaken() || !r.content.unit(squad.unit).wires {
            continue;
        }
        let Some(roster) = r.rosters.get(id) else {
            continue;
        };
        let working = roster
            .members
            .iter()
            .filter_map(|&m| r.agents.get(m))
            .filter(|a| {
                !combat.pinned(a.suppression) && r.map.distance_to(bridge, a.pos) <= rules.reach
            })
            .count();
        if working == 0 {
            continue;
        }
        let work = &mut charges.work.of_mut(squad.side)[bridge.index()];
        let before = *work;
        *work = Duration(work.0 + u32::try_from(working).expect("squads are small"));
        if before < rules.work && *work >= rules.work {
            out.push(PresentationEvent::Wired {
                bridge,
                side: squad.side,
            });
        }
    }
}

#[cfg(test)]
mod tests;
