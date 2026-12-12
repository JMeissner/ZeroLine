//! The forces on the battlefield: squads, and the agents (dots) that belong to them.
//!
//! Field owners (one writer per piece of state):
//! - `orders` writes squad orders.
//! - `behavior::update_squads` writes squad `state`; `morale::update` writes squad `morale`.
//! - `behavior` writes agent `heading` and `desired` (and the stances, in its own store).
//! - `movement` writes agent `prev_pos` and `pos`.
//! - `forces::apply_hits` writes agent `health` and `suppression`.
//! - `forces` spawns agents and squads (`spawn_groups` for a battle's groups and the
//!   mission's attack, `deploy` for squads bought in prep); `forces::despawn_dead` removes
//!   the dead and the withdrawn.
//! - A lifted squad's soldiers leave the map with `forces::embark` and come back with
//!   `forces::land`, which also lands the paratroopers (plan M22).
//!
//! `Rosters` (members, centroid, extent and eye per squad) is derived, rebuilt every tick.

mod agents;
mod damage;
mod deploy;
mod land;
mod riders;
mod rosters;
mod spawn;
mod squads;

pub use agents::{Agent, Agents};
pub use damage::{apply_hits, despawn_dead};
pub use deploy::{DeployReads, deploy};
pub use land::{LandOut, LandReads, Stick, land};
pub use riders::{Rider, embark};
pub use rosters::{Roster, Rosters};
pub use spawn::spawn_groups;
pub use squads::{Squad, SquadOrder, SquadRef, Squads, ZoneApproach};

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::core::ids::AgentId;
use crate::core::math::{Scalar, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[repr(u8)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Side {
    Defender = 0,
    Attacker = 1,
}

impl Side {
    pub const BOTH: [Side; 2] = [Side::Defender, Side::Attacker];

    /// The enemy.
    #[must_use]
    pub fn other(self) -> Side {
        match self {
            Side::Defender => Side::Attacker,
            Side::Attacker => Side::Defender,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Side::Defender => "defender",
            Side::Attacker => "attacker",
        }
    }
}

/// One value per side. A struct, not an array, so the JSON says which is which.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PerSide<T> {
    pub defender: T,
    pub attacker: T,
}

impl<T> PerSide<T> {
    /// The value of `side`, by reference.
    pub fn of(&self, side: Side) -> &T {
        match side {
            Side::Defender => &self.defender,
            Side::Attacker => &self.attacker,
        }
    }

    pub fn of_mut(&mut self, side: Side) -> &mut T {
        match side {
            Side::Defender => &mut self.defender,
            Side::Attacker => &mut self.attacker,
        }
    }
}

impl<T: Copy> PerSide<T> {
    pub fn get(&self, side: Side) -> T {
        match side {
            Side::Defender => self.defender,
            Side::Attacker => self.attacker,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Forces {
    pub agents: Agents,
    pub squads: Squads,
    /// Paratroopers on their way down, in the order they jumped (plan M22).
    pub sticks: Vec<Stick>,
}

impl Forces {
    /// Every agent's `(id, position, body radius)`, for rebuilding the spatial hash.
    pub fn bodies<'a>(
        &'a self,
        content: &'a Content,
    ) -> impl Iterator<Item = (AgentId, Vec2, Scalar)> + 'a {
        self.agents.iter().map(move |(id, a)| {
            let unit = self
                .squads
                .get(a.squad)
                .expect("agents belong to live squads")
                .unit;
            (id, a.pos, content.unit(unit).radius)
        })
    }
}
