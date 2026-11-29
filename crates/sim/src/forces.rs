//! The forces on the battlefield: squads, and the agents (dots) that belong to them.
//!
//! Field owners (one writer per piece of state):
//! - `orders` writes squad orders.
//! - `behavior` writes agent `heading` and `desired`.
//! - `movement` writes agent `prev_pos` and `pos`.
//! - `forces` spawns (and, from M4, removes) agents and squads.

mod agents;
mod spawn;
mod squads;

pub use agents::{Agent, Agents};
pub use spawn::spawn_groups;
pub use squads::{Squad, SquadOrder, SquadRef, Squads};

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::core::ids::AgentId;
use crate::core::math::{Scalar, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[repr(u8)]
pub enum Side {
    Defender = 0,
    Attacker = 1,
}

impl Side {
    pub fn name(self) -> &'static str {
        match self {
            Side::Defender => "defender",
            Side::Attacker => "attacker",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Forces {
    pub agents: Agents,
    pub squads: Squads,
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
