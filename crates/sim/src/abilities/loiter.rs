//! A loitering munition's seeker (plan M21): while its strike's next beat is the loiter,
//! each tick it looks for the enemy vehicle nearest its carrier in the zone, seen by its side
//! or not (it has its own camera). Found, it dives: it lands after the way there at
//! `DIVE_SPEEDUP` times the aircraft's speed.

use crate::abilities::largest::{Sighting, vehicle};
use crate::abilities::{Delivery, Dive, Strike};
use crate::air::Air;
use crate::content::Ability;
use crate::core::clock::{Duration, TICKS_PER_SECOND, Tick};
use crate::core::ids::AgentId;
use crate::core::math::{Scalar, Vec2};

/// A munition dives this many times faster than it cruises.
pub const DIVE_SPEEDUP: Scalar = 2.0;

/// What the seeker found this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seek {
    /// Its carrier is shot down or gone: the strike is over.
    Lost,
    /// Nothing yet (or its carrier hasn't taken off).
    Searching,
    /// A vehicle: the dive.
    Found(Dive),
}

/// What strike `strike` (delivered `by`) finds at `clock`.
pub(super) fn seek(
    strike: &Strike,
    ability: &Ability,
    by: Delivery,
    air: &Air,
    seen: &Sighting<'_>,
    clock: Tick,
) -> Seek {
    let id = match by {
        Delivery::Lost => return Seek::Lost,
        Delivery::Overhead => return Seek::Searching,
        Delivery::Carried { by, .. } => by,
    };
    let Some(carrier) = air.get(id) else {
        return Seek::Lost;
    };
    let Some((agent, at)) = quarry(seen, strike, ability, carrier.pos) else {
        return Seek::Searching;
    };
    let speed = seen.content.aircraft(carrier.def).speed * DIVE_SPEEDUP;
    #[allow(clippy::cast_precision_loss)]
    let seconds = (at - carrier.pos).length() / speed.max(1.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a dive of seconds
    #[allow(clippy::cast_precision_loss)]
    let ticks = (seconds * TICKS_PER_SECOND as Scalar).ceil().max(1.0) as u32;
    Seek::Found(Dive::On {
        agent,
        at,
        began: clock,
        lands: clock + Duration(ticks),
    })
}

/// The enemy vehicle nearest `from` whose middle is in the strike's zone (the first in agent
/// order on a tie), and where it is.
fn quarry(
    seen: &Sighting<'_>,
    strike: &Strike,
    ability: &Ability,
    from: Vec2,
) -> Option<(AgentId, Vec2)> {
    let center = strike.center(ability);
    let r2 = ability.reach() * ability.reach();
    let mut best: Option<(AgentId, Vec2, Scalar)> = None;
    for (id, a) in seen.forces.agents.iter() {
        let Some(squad) = seen.forces.squads.get(a.squad) else {
            continue;
        };
        if squad.side == strike.side
            || (a.pos - center).length_squared() > r2
            || !vehicle(seen.content.unit(squad.unit))
        {
            continue;
        }
        let d = (a.pos - from).length_squared();
        if best.is_none_or(|(_, _, b)| d < b) {
            best = Some((id, a.pos, d));
        }
    }
    best.map(|(id, at, _)| (id, at))
}
