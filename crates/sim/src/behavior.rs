//! What agents want to do. M3: squads hold or move to a point along a flow field; the
//! squad state machine arrives in M5.

mod arrival;
mod status;
mod steer;

pub use arrival::{Arrivals, Slot};
pub use status::{SquadStatus, SquadSummary, summarize};
pub use steer::steer;
