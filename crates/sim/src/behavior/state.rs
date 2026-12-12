//! The squad state machine: how a squad carries out its order. One pure function,
//! `next_state`, holds every transition (plan M5, Decision 3).
//!
//! The order is the intention; the state is how it's carried out right now. A state never
//! copies what the order already says (an advance's target is in the order). After it
//! rallies, a squad goes back to its order.
//!
//! A shaken squad's state holds where it runs (`Rally`, plan M7 Decision 4): picked when it
//! starts falling back or breaks, and kept until its side loses that sector, so a running
//! squad doesn't flip between rally points as the fight moves.

use crate::content::BehaviorRules;
use crate::core::clock::Tick;
use crate::core::math::Scalar;
use crate::forces::{SquadOrder, ZoneApproach};
use crate::territory::Rally;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SquadState {
    /// Standing; soldiers at posts with cover.
    #[default]
    Holding,
    /// Moving to the order's destination.
    Advancing,
    /// Stopped to fight; goes on after `until`.
    InContact { until: Tick },
    /// Moving through fire to the order's target.
    Assaulting,
    /// Shaken: walking back to `to`, still firing.
    FallingBack { since: Tick, to: Rally },
    /// Broken: running to `to`, not firing.
    Routed { since: Tick, to: Rally },
}

impl SquadState {
    /// The state a new squad starts in, for its order.
    pub fn starting(order: SquadOrder) -> SquadState {
        match order {
            SquadOrder::Hold | SquadOrder::Emplaced { .. } => SquadState::Holding,
            SquadOrder::MoveTo { .. }
            | SquadOrder::Garrison { .. }
            | SquadOrder::HoldZone {
                approach: ZoneApproach::Advance,
                ..
            }
            | SquadOrder::Wire { .. }
            | SquadOrder::Construct { .. } => SquadState::Advancing,
            SquadOrder::Assault { .. }
            | SquadOrder::HoldZone {
                approach: ZoneApproach::Assault,
                ..
            } => SquadState::Assaulting,
        }
    }

    /// Whether its soldiers stand still (at posts) rather than move.
    pub fn stopped(self) -> bool {
        matches!(self, SquadState::Holding | SquadState::InContact { .. })
    }

    /// Whether it's falling back or routed: heading for the rally point.
    pub fn shaken(self) -> bool {
        matches!(
            self,
            SquadState::FallingBack { .. } | SquadState::Routed { .. }
        )
    }

    pub fn routed(self) -> bool {
        matches!(self, SquadState::Routed { .. })
    }

    /// Where it runs, while it's shaken.
    pub fn rally(self) -> Option<Rally> {
        match self {
            SquadState::FallingBack { to, .. } | SquadState::Routed { to, .. } => Some(to),
            _ => None,
        }
    }
}

/// What `next_state` knows about one squad this tick. Built once per squad per tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SquadContext {
    pub order: SquadOrder,
    pub morale: Scalar,
    pub now: Tick,
    /// Whether its centroid is at its order's target: inside its slot or its share of the
    /// zone (`Arrivals`), or a little beyond while it holds there.
    pub arrived: bool,
    /// Whether one of its soldiers has a target in his sights.
    pub engaged: bool,
    /// The mean suppression of its soldiers.
    pub suppression: Scalar,
    pub soldiers: u32,
    /// Its soldiers sitting in a building.
    pub seated: u32,
    /// Seats its building still has for its side (garrison orders only).
    pub seats_left: u32,
    /// Where it would run if it were shaken now (`territory::rally_pick`).
    pub rally: Rally,
    /// Whether its side still holds the sector its shaken state runs to (true for home,
    /// and when it isn't shaken).
    pub kept: bool,
}

/// The squad's state next tick, checked in order: routed (stays a minimum time, until
/// morale is back up to `rally`), breaking, falling back (likewise), shaken, then what the
/// order asks for.
pub fn next_state(state: SquadState, c: &SquadContext, rules: &BehaviorRules) -> SquadState {
    let rallied = c.morale >= rules.rally;
    // Where a shaken squad runs: where it ran, unless its side lost that sector.
    let to = match state.rally() {
        Some(to) if c.kept => to,
        _ => c.rally,
    };
    match state {
        SquadState::Routed { since, .. } if !(c.now >= since + rules.rout_for && rallied) => {
            SquadState::Routed { since, to }
        }
        SquadState::Routed { .. } => ordered(state, c, rules),
        _ if c.morale < rules.breaks => SquadState::Routed { since: c.now, to },
        SquadState::FallingBack { since, .. }
            if !(c.now >= since + rules.fall_back_for && rallied) =>
        {
            SquadState::FallingBack { since, to }
        }
        SquadState::FallingBack { .. } => ordered(state, c, rules),
        _ if c.morale < rules.fall_back => SquadState::FallingBack { since: c.now, to },
        _ => ordered(state, c, rules),
    }
}

/// The state the order asks for (row 5 of the table). Holding a zone, and wiring a bridge,
/// read like moving to a point; holding a zone approached by assault, like an assault.
fn ordered(state: SquadState, c: &SquadContext, rules: &BehaviorRules) -> SquadState {
    match c.order {
        SquadOrder::Hold => SquadState::Holding,
        SquadOrder::Emplaced { .. } if c.arrived => SquadState::Holding,
        SquadOrder::MoveTo { .. }
        | SquadOrder::Assault { .. }
        | SquadOrder::HoldZone { .. }
        | SquadOrder::Wire { .. }
        | SquadOrder::Construct { .. }
            if c.arrived =>
        {
            SquadState::Holding
        }
        SquadOrder::Assault { .. }
        | SquadOrder::HoldZone {
            approach: ZoneApproach::Assault,
            ..
        } => SquadState::Assaulting,
        SquadOrder::MoveTo { .. }
        | SquadOrder::HoldZone { .. }
        | SquadOrder::Wire { .. }
        | SquadOrder::Construct { .. }
            if c.engaged || c.suppression >= rules.contact_suppression =>
        {
            SquadState::InContact {
                until: c.now + rules.contact_memory,
            }
        }
        SquadOrder::MoveTo { .. }
        | SquadOrder::HoldZone { .. }
        | SquadOrder::Wire { .. }
        | SquadOrder::Construct { .. } => match state {
            SquadState::InContact { until } if c.now < until => state,
            _ => SquadState::Advancing,
        },
        SquadOrder::Garrison { .. } if c.seated >= c.soldiers || c.seats_left == 0 => {
            SquadState::Holding
        }
        // A gun off its point is being towed there.
        SquadOrder::Garrison { .. } | SquadOrder::Emplaced { .. } => SquadState::Advancing,
    }
}

#[cfg(test)]
mod tests;
