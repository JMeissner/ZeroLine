//! The squad state machine: how a squad carries out its order. One pure function,
//! `next_state`, holds every transition (plan M5, Decision 3).
//!
//! The order is the intention; the state is how it's carried out right now. A state never
//! copies what the order already says (an advance's target is in the order). After it
//! rallies, a squad goes back to its order.

use crate::content::BehaviorRules;
use crate::core::clock::Tick;
use crate::core::math::Scalar;
use crate::forces::SquadOrder;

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
    /// Shaken: walking back to the rally point, still firing.
    FallingBack { since: Tick },
    /// Broken: running to the rally point, not firing.
    Routed { since: Tick },
}

impl SquadState {
    /// The state a new squad starts in, for its order.
    pub fn starting(order: SquadOrder) -> SquadState {
        match order {
            SquadOrder::Hold => SquadState::Holding,
            SquadOrder::MoveTo { .. }
            | SquadOrder::Garrison { .. }
            | SquadOrder::HoldZone { .. } => SquadState::Advancing,
            SquadOrder::Assault { .. } => SquadState::Assaulting,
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
}

/// The squad's state next tick, checked in order: routed (stays a minimum time, until
/// morale is back up to `rally`), breaking, falling back (likewise), shaken, then what the
/// order asks for.
pub fn next_state(state: SquadState, c: &SquadContext, rules: &BehaviorRules) -> SquadState {
    let rallied = c.morale >= rules.rally;
    match state {
        SquadState::Routed { since } if !(c.now >= since + rules.rout_for && rallied) => state,
        SquadState::Routed { .. } => ordered(state, c, rules),
        _ if c.morale < rules.breaks => SquadState::Routed { since: c.now },
        SquadState::FallingBack { since } if !(c.now >= since + rules.fall_back_for && rallied) => {
            state
        }
        SquadState::FallingBack { .. } => ordered(state, c, rules),
        _ if c.morale < rules.fall_back => SquadState::FallingBack { since: c.now },
        _ => ordered(state, c, rules),
    }
}

/// The state the order asks for (row 5 of the table). Holding a zone reads like moving to
/// its share of it.
fn ordered(state: SquadState, c: &SquadContext, rules: &BehaviorRules) -> SquadState {
    match c.order {
        SquadOrder::Hold => SquadState::Holding,
        SquadOrder::MoveTo { .. } | SquadOrder::Assault { .. } | SquadOrder::HoldZone { .. }
            if c.arrived =>
        {
            SquadState::Holding
        }
        SquadOrder::MoveTo { .. } | SquadOrder::HoldZone { .. }
            if c.engaged || c.suppression >= rules.contact_suppression =>
        {
            SquadState::InContact {
                until: c.now + rules.contact_memory,
            }
        }
        SquadOrder::MoveTo { .. } | SquadOrder::HoldZone { .. } => match state {
            SquadState::InContact { until } if c.now < until => state,
            _ => SquadState::Advancing,
        },
        SquadOrder::Assault { .. } => SquadState::Assaulting,
        SquadOrder::Garrison { .. } if c.seated >= c.soldiers || c.seats_left == 0 => {
            SquadState::Holding
        }
        SquadOrder::Garrison { .. } => SquadState::Advancing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::clock::Duration;
    use crate::core::ids::DestructibleId;
    use crate::core::math::vec2;
    use crate::testing::shipped_content;

    fn rules() -> BehaviorRules {
        shipped_content().behavior().clone()
    }

    const MOVE: SquadOrder = SquadOrder::MoveTo {
        to: crate::core::math::Vec2 { x: 10.0, y: 0.0 },
    };

    fn calm(order: SquadOrder) -> SquadContext {
        SquadContext {
            order,
            morale: 1.0,
            now: Tick(1000),
            arrived: false,
            engaged: false,
            suppression: 0.0,
            soldiers: 10,
            seated: 0,
            seats_left: 12,
        }
    }

    fn next(state: SquadState, c: SquadContext) -> SquadState {
        next_state(state, &c, &rules())
    }

    #[test]
    fn a_routed_squad_stays_routed_until_the_time_is_up_and_morale_is_back() {
        let routed = SquadState::Routed { since: Tick(900) };
        // Full morale, but only 100 of 240 ticks have passed.
        assert_eq!(next(routed, calm(MOVE)), routed);
        let later = SquadContext {
            now: Tick(900) + rules().rout_for,
            ..calm(MOVE)
        };
        assert_eq!(next(routed, later), SquadState::Advancing);
        let shaky = SquadContext {
            morale: 0.5,
            ..later
        };
        assert_eq!(next(routed, shaky), routed);
    }

    #[test]
    fn low_morale_breaks_a_squad() {
        let c = SquadContext {
            morale: 0.1,
            ..calm(MOVE)
        };
        assert_eq!(
            next(SquadState::Advancing, c),
            SquadState::Routed { since: Tick(1000) }
        );
        // Routing beats falling back.
        let falling = SquadState::FallingBack { since: Tick(999) };
        assert_eq!(next(falling, c), SquadState::Routed { since: Tick(1000) });
    }

    #[test]
    fn a_shaken_squad_falls_back_for_a_while_then_returns_to_its_order() {
        let c = SquadContext {
            morale: 0.4,
            ..calm(SquadOrder::Hold)
        };
        let falling = SquadState::FallingBack { since: Tick(1000) };
        assert_eq!(next(SquadState::Holding, c), falling);
        let recovered = SquadContext {
            morale: 0.7,
            now: Tick(1000) + Duration(rules().fall_back_for.0 - 1),
            ..c
        };
        assert_eq!(next(falling, recovered), falling);
        let done = SquadContext {
            now: Tick(1000) + rules().fall_back_for,
            ..recovered
        };
        assert_eq!(next(falling, done), SquadState::Holding);
        // Between fallBack and rally, it stays out.
        let middling = SquadContext {
            morale: 0.5,
            ..done
        };
        assert_eq!(next(falling, middling), falling);
    }

    #[test]
    fn hold_holds() {
        assert_eq!(
            next(SquadState::Advancing, calm(SquadOrder::Hold)),
            SquadState::Holding
        );
    }

    #[test]
    fn an_advance_stops_on_contact_remembers_it_then_goes_on() {
        assert_eq!(next(SquadState::Holding, calm(MOVE)), SquadState::Advancing);
        let seen = SquadContext {
            engaged: true,
            ..calm(MOVE)
        };
        let memory = rules().contact_memory;
        let contact = SquadState::InContact {
            until: Tick(1000) + memory,
        };
        assert_eq!(next(SquadState::Advancing, seen), contact);
        // Shot at from somewhere it can't see: still contact.
        let fired_on = SquadContext {
            suppression: 0.3,
            ..calm(MOVE)
        };
        assert_eq!(next(SquadState::Advancing, fired_on), contact);
        // Remembered for `memory`, then the advance resumes.
        let quiet = SquadContext {
            now: Tick(1000) + Duration(memory.0 - 1),
            ..calm(MOVE)
        };
        assert_eq!(next(contact, quiet), contact);
        let later = SquadContext {
            now: Tick(1000) + memory,
            ..calm(MOVE)
        };
        assert_eq!(next(contact, later), SquadState::Advancing);
    }

    #[test]
    fn an_advance_that_arrived_holds() {
        let there = SquadContext {
            arrived: true,
            engaged: true,
            ..calm(MOVE)
        };
        assert_eq!(next(SquadState::Advancing, there), SquadState::Holding);
    }

    #[test]
    fn an_assault_ignores_contact_until_it_arrives() {
        let assault = SquadOrder::Assault { to: vec2(5.0, 5.0) };
        let fire = SquadContext {
            engaged: true,
            suppression: 0.6,
            ..calm(assault)
        };
        assert_eq!(next(SquadState::Assaulting, fire), SquadState::Assaulting);
        let there = SquadContext {
            arrived: true,
            ..fire
        };
        assert_eq!(next(SquadState::Assaulting, there), SquadState::Holding);
    }

    #[test]
    fn garrisoning_ends_when_everyone_sits_or_no_seat_is_left() {
        let order = SquadOrder::Garrison {
            building: DestructibleId(2),
        };
        assert_eq!(
            next(SquadState::Holding, calm(order)),
            SquadState::Advancing
        );
        let seated = SquadContext {
            seated: 10,
            ..calm(order)
        };
        assert_eq!(next(SquadState::Advancing, seated), SquadState::Holding);
        let full = SquadContext {
            seated: 4,
            seats_left: 0,
            ..calm(order)
        };
        assert_eq!(next(SquadState::Advancing, full), SquadState::Holding);
    }

    #[test]
    fn holding_a_zone_reads_like_moving_to_it() {
        let zone = SquadOrder::HoldZone {
            zone: crate::zones::ZoneRef {
                index: 1,
                version: 1,
            },
        };
        assert_eq!(SquadState::starting(zone), SquadState::Advancing);
        assert_eq!(next(SquadState::Holding, calm(zone)), SquadState::Advancing);
        let there = SquadContext {
            arrived: true,
            ..calm(zone)
        };
        assert_eq!(next(SquadState::Advancing, there), SquadState::Holding);
        let fire = SquadContext {
            engaged: true,
            ..calm(zone)
        };
        assert!(matches!(
            next(SquadState::Advancing, fire),
            SquadState::InContact { .. }
        ));
        // After a fall back it goes back to its zone.
        let falling = SquadState::FallingBack { since: Tick(0) };
        assert_eq!(next(falling, calm(zone)), SquadState::Advancing);
    }

    #[test]
    fn new_squads_start_in_their_order_state() {
        assert_eq!(SquadState::starting(MOVE), SquadState::Advancing);
        assert_eq!(
            SquadState::starting(SquadOrder::Assault { to: vec2(0.0, 0.0) }),
            SquadState::Assaulting
        );
        assert_eq!(SquadState::starting(SquadOrder::Hold), SquadState::Holding);
    }
}
