//! Presentation events: what the client is told happened this tick. JSON, tagged by `kind`.

use serde::Serialize;

use crate::core::ids::DestructibleId;
use crate::orders::Command;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum PresentationEvent {
    /// A command that couldn't be applied, and why (`"no such squad"`).
    CommandRejected { reason: String, command: Command },
    /// A bridge or building was destroyed.
    Demolished { target: DestructibleId },
}
