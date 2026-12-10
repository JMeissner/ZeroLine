//! What squads and soldiers decide to do.
//!
//! - `update_squads` moves each squad through its state machine (`next_state`): holding,
//!   advancing, in contact, assaulting, falling back, routed. The only writer of squad
//!   states.
//! - `update_agents` gives each soldier a stance: free, at a post with cover, or seated in a
//!   building. The only writer of the stances.
//! - `steer` turns states and stances into each agent's heading and desired velocity.
//! - Out of contact, a soldier does both of the last only every few ticks (`Cadence`).
//! - `destination` and `objective` say where a squad is going; `summarize` derives the
//!   statuses the client shows.

mod arrival;
mod cadence;
mod cover;
mod destination;
mod squads;
mod stances;
mod state;
mod status;
mod steer;

pub use arrival::{Arrivals, Bearings, Share, Slot};
pub use cadence::{Cadence, Intents};
pub use destination::{Destination, destination, objective};
pub use squads::{Reads, update_squads};
pub use stances::{Occupancy, Stance, Stances, update_agents};
pub use state::{SquadContext, SquadState, next_state};
pub use status::{Picture, SquadStatus, SquadSummary, summarize};
pub use steer::steer;

/// The behavior store: each soldier's stance. Written only by `update_agents`.
#[derive(Clone, Debug, Default)]
pub struct Behavior {
    pub stances: Stances,
}
