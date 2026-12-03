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
        rally: Rally::Home,
        kept: true,
    }
}

fn next(state: SquadState, c: SquadContext) -> SquadState {
    next_state(state, &c, &rules())
}

#[test]
fn a_routed_squad_stays_routed_until_the_time_is_up_and_morale_is_back() {
    let routed = SquadState::Routed {
        since: Tick(900),
        to: Rally::Home,
    };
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
        SquadState::Routed {
            since: Tick(1000),
            to: Rally::Home
        }
    );
    // Routing beats falling back.
    let falling = SquadState::FallingBack {
        since: Tick(999),
        to: Rally::Home,
    };
    assert_eq!(
        next(falling, c),
        SquadState::Routed {
            since: Tick(1000),
            to: Rally::Home
        }
    );
}

#[test]
fn a_shaken_squad_falls_back_for_a_while_then_returns_to_its_order() {
    let c = SquadContext {
        morale: 0.4,
        ..calm(SquadOrder::Hold)
    };
    let falling = SquadState::FallingBack {
        since: Tick(1000),
        to: Rally::Home,
    };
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
fn a_shaken_squad_keeps_its_rally_point_until_its_side_loses_it() {
    use crate::core::ids::SectorId;
    let (front, rear) = (Rally::Sector(SectorId(1)), Rally::Sector(SectorId(0)));
    let shaken = SquadContext {
        morale: 0.4,
        rally: rear,
        ..calm(SquadOrder::Hold)
    };
    let falling = next(SquadState::Holding, shaken);
    assert_eq!(
        falling,
        SquadState::FallingBack {
            since: Tick(1000),
            to: rear
        }
    );
    // The fight moved: the pick is now the front. It keeps running to the rear.
    let moved = SquadContext {
        rally: front,
        now: Tick(1001),
        ..shaken
    };
    assert_eq!(next(falling, moved), falling);
    // It breaks: still to the rear.
    let broken = SquadContext {
        morale: 0.1,
        ..moved
    };
    assert_eq!(
        next(falling, broken),
        SquadState::Routed {
            since: Tick(1001),
            to: rear
        }
    );
    // Its side lost the rear: it picks again.
    let lost = SquadContext {
        kept: false,
        ..moved
    };
    assert_eq!(
        next(falling, lost),
        SquadState::FallingBack {
            since: Tick(1000),
            to: front
        }
    );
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
    let zone = SquadOrder::hold_zone(crate::zones::ZoneRef {
        index: 1,
        version: 1,
    });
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
    let falling = SquadState::FallingBack {
        since: Tick(0),
        to: Rally::Home,
    };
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

#[test]
fn holding_a_zone_by_assault_assaults_until_it_has_arrived() {
    let zone = SquadOrder::HoldZone {
        zone: crate::zones::ZoneRef {
            index: 1,
            version: 1,
        },
        approach: crate::forces::ZoneApproach::Assault,
    };
    assert_eq!(SquadState::starting(zone), SquadState::Assaulting);
    let engaged = SquadContext {
        engaged: true,
        ..calm(zone)
    };
    assert_eq!(
        next(SquadState::Assaulting, engaged),
        SquadState::Assaulting
    );
    let there = SquadContext {
        arrived: true,
        ..calm(zone)
    };
    assert_eq!(next(SquadState::Assaulting, there), SquadState::Holding);
}
