//! The record of the battle (plan M10, Decision 7): counts and dated moments, kept from the
//! tick's presentation events. `note` is its only writer; it runs after every system that
//! reports. The score and the debrief read it (`score::card`, `breach`).

mod breach;

pub use breach::{Breach, breach};

use serde::Serialize;

use crate::ai::{Report, Tactic, Why};
use crate::content::Content;
use crate::core::clock::Tick;
use crate::core::events::EventQueue;
use crate::core::ids::{AbilityDefId, DestructibleId, SectorId};
use crate::core::math::Vec2;
use crate::forces::{Forces, PerSide, Side};
use crate::map::{DestructibleKind, Map};
use crate::mission::Mission;
use crate::output::PresentationEvent;

/// What the record counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Counts {
    /// Soldiers per side when the assault started (the attacker's first wave not included).
    pub start: PerSide<u32>,
    /// The attacker's soldiers that arrived with its waves.
    pub arrived: u32,
    /// The player's starting sectors the enemy took (each time).
    pub lost: u32,
    /// The player's starting sectors it took back (each time).
    pub retaken: u32,
    /// Squads bought during the assault, per side.
    pub bought: PerSide<u32>,
    /// Strikes called per side.
    pub strikes: PerSide<u32>,
    /// Bridges blown.
    pub blown: u32,
}

/// Something that happened, and where.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum Moment {
    SectorTaken {
        sector: SectorId,
        by: Side,
    },
    /// `unit` is an index into the catalog's units; `at` the squad's centroid.
    SquadBroke {
        side: Side,
        unit: u16,
        at: Vec2,
    },
    /// `at` is where its last soldier fell.
    SquadDestroyed {
        side: Side,
        unit: u16,
        at: Vec2,
    },
    /// The enemy commander's report: a push gathers at `at`, opposite `sector`.
    Massing {
        sector: SectorId,
        at: Vec2,
    },
    /// The push goes in.
    Attacking {
        sector: SectorId,
    },
    /// `ability` is an index into the catalog's abilities.
    Strike {
        side: Side,
        ability: AbilityDefId,
        at: Vec2,
    },
    Wired {
        bridge: DestructibleId,
        side: Side,
    },
    Blown {
        bridge: DestructibleId,
    },
    Wave {
        wave: u16,
    },
    /// The enemy commander attacks by `tactic`, for `why`: from its first push, and again
    /// at each change of tactic (plan M17).
    Plays {
        tactic: Tactic,
        why: Why,
    },
    /// Its push on `sector` was spent.
    Spent {
        sector: SectorId,
    },
    /// It moved a gathering from opposite `from` to opposite `to`.
    Shifted {
        from: SectorId,
        to: SectorId,
    },
}

/// A moment and the tick it happened in.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Timed {
    pub tick: u32,
    pub moment: Moment,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Record {
    counts: Counts,
    /// In tick order.
    moments: Vec<Timed>,
}

impl Record {
    pub fn counts(&self) -> &Counts {
        &self.counts
    }

    pub fn moments(&self) -> &[Timed] {
        &self.moments
    }
}

/// What `note` reads besides the events.
pub struct Reads<'a> {
    pub mission: &'a Mission,
    pub content: &'a Content,
    pub forces: &'a Forces,
    pub map: &'a Map,
    pub clock: Tick,
    /// How the enemy commander attacks now, and why (`Commander::playing`).
    pub playing: Option<(Tactic, Why)>,
}

/// Adds this tick's events to the record.
pub fn note(record: &mut Record, events: &EventQueue<PresentationEvent>, r: &Reads<'_>) {
    let player = r.mission.player;
    let wave_soldiers = |wave: u16| -> u32 {
        r.mission.waves.get(usize::from(wave)).map_or(0, |w| {
            w.groups
                .iter()
                .map(|g| g.count * r.content.unit(g.unit).squad_size)
                .sum()
        })
    };
    let moment = |record: &mut Record, moment| {
        record.moments.push(Timed {
            tick: r.clock.0,
            moment,
        });
    };
    if let Some((tactic, why)) = r.playing {
        let last = record.moments.iter().rev().find_map(|t| match t.moment {
            Moment::Plays { tactic, .. } => Some(tactic),
            _ => None,
        });
        if last != Some(tactic) {
            moment(record, Moment::Plays { tactic, why });
        }
    }
    for event in events {
        match *event {
            PresentationEvent::AssaultStarted => {
                let mut start = soldiers(r.forces);
                // Wave 0 arrives in the same tick; it counts as arrived, not as the start.
                let arriving: u32 = events
                    .iter()
                    .filter_map(|e| match *e {
                        PresentationEvent::WaveArrived { wave } => Some(wave_soldiers(wave)),
                        _ => None,
                    })
                    .sum();
                start.attacker = start.attacker.saturating_sub(arriving);
                record.counts.start = start;
            }
            PresentationEvent::WaveArrived { wave } => {
                record.counts.arrived += wave_soldiers(wave);
                moment(record, Moment::Wave { wave });
            }
            PresentationEvent::SectorTaken { sector, by } => {
                let sector = SectorId(sector);
                if r.mission.starting.of(player).contains(&sector) {
                    if by == player {
                        record.counts.retaken += 1;
                    } else {
                        record.counts.lost += 1;
                    }
                }
                moment(record, Moment::SectorTaken { sector, by });
            }
            PresentationEvent::SquadBroke { side, unit, at, .. } => {
                moment(record, Moment::SquadBroke { side, unit, at });
            }
            PresentationEvent::SquadDestroyed { side, unit, at, .. } => {
                moment(record, Moment::SquadDestroyed { side, unit, at });
            }
            PresentationEvent::Intel { report } => match report {
                Report::Massing { sector, at, .. } => {
                    moment(record, Moment::Massing { sector, at });
                }
                Report::Attacking { sector } => moment(record, Moment::Attacking { sector }),
                Report::Regrouping { sector } => moment(record, Moment::Spent { sector }),
                Report::Shifting { from, to } => moment(record, Moment::Shifted { from, to }),
                Report::Probing { .. }
                | Report::ReserveCommitted { .. }
                | Report::Avoiding { .. }
                | Report::Exploiting { .. }
                | Report::Column { .. }
                | Report::Fixing { .. }
                | Report::Bypassing { .. }
                | Report::Sieging { .. }
                | Report::Infiltrating { .. }
                | Report::Changing { .. } => {}
            },
            PresentationEvent::StrikeCalled { side, ability, at } => {
                let ability = AbilityDefId(ability);
                *record.counts.strikes.of_mut(side) += 1;
                moment(record, Moment::Strike { side, ability, at });
            }
            PresentationEvent::SquadRecruited { side, .. } => {
                *record.counts.bought.of_mut(side) += 1;
            }
            PresentationEvent::Wired { bridge, side } => {
                moment(record, Moment::Wired { bridge, side });
            }
            PresentationEvent::Demolished { target }
                if r.map.destructible(target).kind == DestructibleKind::Bridge =>
            {
                record.counts.blown += 1;
                moment(record, Moment::Blown { bridge: target });
            }
            _ => {}
        }
    }
}

/// Soldiers alive per side.
fn soldiers(forces: &Forces) -> PerSide<u32> {
    let mut out = PerSide::default();
    for (_, a) in forces.agents.iter() {
        if let Some(s) = forces.squads.get(a.squad) {
            *out.of_mut(s.side) += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests;
