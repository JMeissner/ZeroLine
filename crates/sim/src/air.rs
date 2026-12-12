//! What flies (plan M18): the aircraft of the strikes in flight. `air` is the only writer of
//! them: `fly` launches each strike's carriers, moves them along their flights (a loitering
//! munition into its dive once its strike has found a vehicle), crashes the downed and lets
//! the patrolling fire (plan M21); `apply_hits` takes AA's and fighters' hits off their
//! health; `load` takes a lifted squad aboard (plan M22).
//!
//! An aircraft follows its strike's timeline, never the other way round: a plane reaches its
//! run when the strike's first bomb is due, a drone its circle when its reveal starts. So a
//! strike's impacts come when they did before aircraft existed; what changes is that a
//! downed carrier's impacts don't come at all, and a damaged one's land off their point
//! (`abilities::run` reads this store for both).

mod flight;
mod fly;
#[cfg(test)]
mod helicopter_tests;
mod hits;
pub mod path;
mod patrol;
mod run;
#[cfg(test)]
mod station_tests;
pub mod stops;
#[cfg(test)]
mod tests;

pub use flight::Flight;
pub use fly::{FlyOut, FlyReads, fly, load};
pub use hits::apply_hits;

use slotmap::SlotMap;

use crate::content::Content;
use crate::core::clock::Tick;
use crate::core::ids::{AircraftDefId, AircraftId, SquadId, StrikeId};
use crate::core::math::{Scalar, Vec2};
use crate::forces::{Rider, Side};

/// The aircraft in flight, in the order they took off.
#[derive(Clone, Debug, Default)]
pub struct Air {
    aircraft: SlotMap<AircraftId, Aircraft>,
}

/// One aircraft: what it is, whose and which strike's carrier it is, its health, where it
/// is (written every tick from its flight) and how it flies.
#[derive(Clone, Debug, PartialEq)]
pub struct Aircraft {
    pub side: Side,
    pub def: AircraftDefId,
    /// The strike it flies, and which of its carriers it is.
    pub strike: StrikeId,
    pub carrier: u8,
    pub health: Scalar,
    pub pos: Vec2,
    /// rad, 0 = +x.
    pub heading: Scalar,
    pub flight: Flight,
    /// What it does besides carrying its strike's beats (plan M21).
    pub duty: Duty,
    /// Who rides in it (plan M22).
    pub cargo: Cargo,
}

/// What an aircraft carries besides its strike's beats (plan M22).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Cargo {
    #[default]
    Empty,
    /// The soldiers of `squad`, which stays in the squad store without any on the map. If the
    /// aircraft crashes they're lost.
    Squad { squad: SquadId, riders: Vec<Rider> },
}

/// What an aircraft does on its own (plan M21).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Duty {
    /// Only what its strike's beats do.
    Carry,
    /// From `from` to `until` it fires its weapon at the enemy aircraft over the disc of
    /// `radius` m round `center`, or at the enemy its side sees on the ground there (plan
    /// M22), its next shot no sooner than `next_shot`.
    Patrol {
        center: Vec2,
        radius: Scalar,
        from: Tick,
        until: Tick,
        next_shot: Tick,
    },
}

impl Aircraft {
    /// Whether it's been shot down and is falling.
    pub fn falling(&self) -> bool {
        matches!(self.flight, Flight::Falling { .. })
    }

    /// Its health over its kind's (1 unhurt, 0 at the end).
    pub fn health_share(&self, content: &Content) -> Scalar {
        (self.health / content.aircraft(self.def).health.max(1.0)).clamp(0.0, 1.0)
    }

    /// When it hit the ground or will, if it's falling.
    pub fn crashes_at(&self, content: &Content) -> Option<Tick> {
        match self.flight {
            Flight::Falling { since, .. } => Some(since + content.air().fall),
            _ => None,
        }
    }
}

/// What a strike's carrier is doing, as its strike sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Carried {
    /// Flying: its impacts land up to `spread` m off their point (0 unhurt).
    Flying { id: AircraftId, spread: Scalar },
    /// Shot down (falling or crashed), or gone: what it carried won't come.
    Lost,
}

impl Air {
    pub fn get(&self, id: AircraftId) -> Option<&Aircraft> {
        self.aircraft.get(id)
    }

    /// Every aircraft, in the order they took off.
    pub fn iter(&self) -> impl Iterator<Item = (AircraftId, &Aircraft)> {
        self.aircraft.iter()
    }

    pub fn len(&self) -> usize {
        self.aircraft.len()
    }

    pub fn is_empty(&self) -> bool {
        self.aircraft.is_empty()
    }

    /// The `carrier`-th carrier of `strike`, as the strike sees it.
    pub fn carried(&self, content: &Content, strike: StrikeId, carrier: u8) -> Carried {
        self.aircraft
            .iter()
            .find(|(_, a)| a.strike == strike && a.carrier == carrier)
            .filter(|(_, a)| !a.falling())
            .map_or(Carried::Lost, |(id, a)| Carried::Flying {
                id,
                spread: content.air().damaged_scatter * (1.0 - a.health_share(content)),
            })
    }

    /// Whether `id` is still in the air and not falling.
    pub fn flying(&self, id: AircraftId) -> bool {
        self.aircraft.get(id).is_some_and(|a| !a.falling())
    }

    #[cfg(test)]
    pub(crate) fn insert_for_test(&mut self, a: Aircraft) -> AircraftId {
        self.aircraft.insert(a)
    }

    #[cfg(test)]
    pub(crate) fn get_mut_for_test(&mut self, id: AircraftId) -> Option<&mut Aircraft> {
        self.aircraft.get_mut(id)
    }
}
