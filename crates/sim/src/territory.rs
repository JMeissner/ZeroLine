//! Territory: who holds each sector, how far the other side is to taking it, and the
//! attacker's momentum. `update` is the only writer (plan M7, Decisions 1, 2 and 8).
//!
//! A sector is taken by standing in it. Each tick `update` counts each side's **presence**
//! per sector (soldiers standing in it whose squad isn't falling back or routed), moves each
//! sector's capture progress, and hands the sector over when it reaches 1. Momentum rises
//! when the attacker takes a sector, falls when the defender takes one back, and decays.
//!
//! Stored: each sector's `Control` and the momentum. Derived, rebuilt each tick or on a map
//! change, never hashed: presence, and which borders soldiers (and each movement class)
//! can cross. Derived on
//! demand: `contested`, `safe`, supply (`supply.rs`), the rally pick and forward sectors
//! (`places.rs`).

mod places;
mod presence;
mod supply;
#[cfg(test)]
mod tests;

pub use places::{Rally, arrival, forward, rally_pick};
pub use presence::count_presence;

use crate::content::Content;
use crate::core::clock::Tick;
use crate::core::events::{EventQueue, MapChanged};
use crate::core::ids::{MovementClassId, SectorId};
use crate::core::math::Scalar;
use crate::forces::{Forces, PerSide, Side};
use crate::map::Map;
use crate::mission::Mission;
use crate::output::PresentationEvent;

/// Who holds a sector, since when, and how far the other side is to taking it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Control {
    pub holder: Side,
    /// The tick it changed hands (`Tick(0)` for the mission's starting holder).
    pub since: Tick,
    /// 0–1: how far the other side is to taking it.
    pub capture: Scalar,
}

#[derive(Clone, Debug)]
pub struct Territory {
    /// Per sector. Written only by `update`.
    control: Vec<Control>,
    /// 0–1, the attacker's. Written only by `update`.
    momentum: Scalar,
    /// Per sector: the side that holds it at the start. Static, from the mission.
    starting: Vec<Side>,
    /// Per sector: soldiers standing in it. Derived, rebuilt every tick.
    presence: Vec<PerSide<u16>>,
    /// Per border (`Sectors::borders` order): whether soldiers can walk across it.
    /// Derived from the ground, rebuilt on `MapChanged`.
    crossable: Vec<bool>,
    /// Per movement class, per border: whether that class can cross it, structures aside.
    /// Derived from the ground, rebuilt on `MapChanged`.
    crossable_by: Vec<Vec<bool>>,
}

/// Nobody.
pub const NOBODY: PerSide<u16> = PerSide {
    defender: 0,
    attacker: 0,
};

impl Territory {
    /// Every sector held by its starting holder, no momentum, nobody present.
    pub fn new(map: &Map, mission: &Mission, content: &Content) -> Territory {
        let mut starting = vec![Side::Defender; map.sectors.len()];
        for side in Side::BOTH {
            for s in mission.starting.of(side) {
                starting[s.index()] = side;
            }
        }
        Territory {
            control: starting
                .iter()
                .map(|&holder| Control {
                    holder,
                    since: Tick(0),
                    capture: 0.0,
                })
                .collect(),
            momentum: 0.0,
            presence: vec![NOBODY; map.sectors.len()],
            crossable: supply::crossable(map),
            crossable_by: supply::crossable_by(map, content),
            starting,
        }
    }

    pub fn control(&self, sector: SectorId) -> &Control {
        &self.control[sector.index()]
    }

    /// Every sector's control, in sector order.
    pub fn controls(&self) -> &[Control] {
        &self.control
    }

    pub fn holder(&self, sector: SectorId) -> Side {
        self.control[sector.index()].holder
    }

    /// The attacker's momentum, 0–1.
    pub fn momentum(&self) -> Scalar {
        self.momentum
    }

    /// Whether `side` holds `sector` at the start.
    pub fn starting(&self, sector: SectorId, side: Side) -> bool {
        self.starting[sector.index()] == side
    }

    /// Soldiers of each side standing in `sector` (not falling back or routed).
    pub fn presence(&self, sector: SectorId) -> PerSide<u16> {
        self.presence[sector.index()]
    }

    /// Both sides have soldiers in it.
    pub fn contested(&self, sector: SectorId) -> bool {
        let p = self.presence(sector);
        p.defender > 0 && p.attacker > 0
    }

    /// No soldier of `side`'s enemy is in it.
    pub fn safe(&self, sector: SectorId, side: Side) -> bool {
        self.presence(sector).get(side.other()) == 0
    }

    /// Per border, whether soldiers can walk across it.
    pub fn crossable(&self) -> &[bool] {
        &self.crossable
    }

    /// Per border, whether a unit of movement class `class` can cross it (structures aside:
    /// the enemy's roadblock may be unseen).
    pub fn crossable_by(&self, class: MovementClassId) -> &[bool] {
        &self.crossable_by[class.index()]
    }

    /// Per sector: whether its holder can reach one of its own starting sectors through
    /// sectors it holds, over borders soldiers can walk across.
    pub fn supplied(&self, map: &Map) -> Vec<bool> {
        supply::supplied(self, map)
    }

    /// Per sector: whether `from`'s holder can walk to it from `from` through sectors it
    /// holds, over crossable borders (who's cut off from home behind a blown bridge).
    pub fn connected(&self, map: &Map, from: SectorId) -> Vec<bool> {
        supply::connected(self, map, from)
    }

    /// Recounts presence from the agents (after a test or `Sim::new` placed them).
    pub fn recount(&mut self, forces: &Forces, map: &Map) {
        count_presence(&mut self.presence, forces, map);
    }

    /// Sets a sector's control and the momentum by hand (tests).
    #[cfg(test)]
    pub fn set(&mut self, sector: SectorId, control: Control, momentum: Scalar) {
        self.control[sector.index()] = control;
        self.momentum = momentum;
    }
}

/// Counts presence from the soldiers' new positions; moves each sector's capture
/// progress; hands over the sectors that reach 1 (pushing `SectorTaken`); moves the
/// momentum; and rebuilds the crossable borders when the map changed.
pub fn update(
    territory: &mut Territory,
    forces: &Forces,
    map: &Map,
    content: &Content,
    clock: Tick,
    map_changed: &EventQueue<MapChanged>,
    out: &mut EventQueue<PresentationEvent>,
) {
    if !map_changed.is_empty() {
        territory.crossable = supply::crossable(map);
        territory.crossable_by = supply::crossable_by(map, content);
    }
    count_presence(&mut territory.presence, forces, map);
    let rules = content.territory();
    let enough = u16::try_from(rules.capture_soldiers).unwrap_or(u16::MAX);
    let Territory {
        control,
        momentum,
        presence,
        ..
    } = territory;
    for (i, (c, p)) in control.iter_mut().zip(presence.iter()).enumerate() {
        let taker = c.holder.other();
        let (takers, holders) = (p.get(taker), p.get(c.holder));
        if takers < enough {
            c.capture = (c.capture - rules.capture_decay).max(0.0);
        } else if Scalar::from(takers) >= rules.outnumber * Scalar::from(holders) {
            c.capture += rules.capture_rate;
        }
        // Otherwise contested: the progress stays.
        if c.capture < 1.0 {
            continue;
        }
        *c = Control {
            holder: taker,
            since: clock,
            capture: 0.0,
        };
        *momentum += match taker {
            Side::Attacker => rules.momentum_taken,
            Side::Defender => -rules.momentum_retaken,
        };
        out.push(PresentationEvent::SectorTaken {
            sector: u16::try_from(i).expect("sectors fit in u16"),
            by: taker,
        });
    }
    *momentum = (*momentum - rules.momentum_decay).clamp(0.0, 1.0);
}
