//! `wire` and `blow`: the checks, in order, and what they request.

use super::*;
use crate::core::clock::Duration;
use crate::objectives::{Outcome, WinReason};

const NORTH: DestructibleId = DestructibleId(0);
const HOUSE: DestructibleId = DestructibleId(2);

/// 60 × 24 m, a river at x = 28–32 m with *North* bridge (y = 6–8 m) and *South* (y =
/// 16–18 m), a house on the west bank. Engineers and a rifle squad of the defender's west of
/// North bridge, an enemy rifle squad on the east bank. In the assault.
fn world() -> World {
    let row = "..............~~..............";
    let map = TestMap::rows(&[row; 12])
        .bridge("North", rect(13, 3, 4, 1))
        .bridge("South", rect(13, 8, 4, 1))
        .building("House", rect(2, 9, 2, 2), 4);
    TestWorld::shipped()
        .map(map)
        .squad(
            "engineers",
            Side::Defender,
            SquadOrder::Hold,
            &[at(22.0, 6.0), at(23.0, 6.0)],
        )
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &[at(20.0, 10.0)],
        )
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &[at(50.0, 10.0)],
        )
        .build()
}

fn wire(squad: SquadRef, bridge: DestructibleId) -> Order {
    Order::Wire { squad, bridge }
}

#[test]
fn wiring_checks_the_squad_its_unit_and_the_bridge_in_order() {
    let mut w = world();
    let s = refs(&w);
    assert_eq!(reason(&mut w, wire(s[2], NORTH)), "Not your squad");
    assert_eq!(
        reason(&mut w, wire(s[1], NORTH)),
        "Engineers can wire bridges, Rifle squad can't"
    );
    assert_eq!(
        reason(&mut w, wire(s[0], HOUSE)),
        "Only bridges can be wired"
    );
    assert_eq!(
        reason(&mut w, wire(s[0], DestructibleId(9))),
        "no such bridge: 9"
    );
    step(
        &mut w,
        &[Command::new(Order::DebugDemolish { target: NORTH })],
    );
    assert_eq!(reason(&mut w, wire(s[0], NORTH)), "North is already down");
}

#[test]
fn wiring_sends_the_engineers_to_the_nearer_end() {
    let mut w = world();
    let s = refs(&w);
    assert_eq!(
        rejections(&mut w, &[Command::new(wire(s[0], NORTH))]),
        [] as [String; 0]
    );
    let squad = w.forces.squads.iter().next().unwrap().1;
    assert_eq!(squad.order, SquadOrder::Wire { bridge: NORTH });
    let d =
        crate::behavior::objective(squad, &w.mission.home, &w.zones, &w.map, &w.content).unwrap();
    // The defender's home is on the west edge: the west end, one free cell past the 2 m
    // the blast reaches beyond the bridge (x = 26 m).
    assert_eq!(d.point, at(21.0, 7.0));
}

#[test]
fn blowing_needs_the_assault_a_standing_bridge_and_the_wiring() {
    let mut w = world();
    let blow = |bridge| Order::Blow { bridge };
    assert_eq!(reason(&mut w, blow(HOUSE)), "Only bridges can be blown");
    assert_eq!(reason(&mut w, blow(NORTH)), "North isn't wired yet: 0%");
    let rules = w.content.combat().wire;
    w.charges
        .set(Side::Defender, NORTH, Duration(rules.work.0 * 45 / 100));
    assert_eq!(reason(&mut w, blow(NORTH)), "North isn't wired yet: 45%");
    // The enemy's wiring isn't the player's.
    w.charges.set(Side::Defender, NORTH, Duration(0));
    w.charges.set(Side::Attacker, NORTH, rules.work);
    assert_eq!(reason(&mut w, blow(NORTH)), "North isn't wired yet: 0%");
    w.charges.set(Side::Defender, NORTH, rules.work);
    assert_eq!(
        rejections(
            &mut w,
            &[Command::new(blow(NORTH)), Command::new(blow(NORTH))]
        ),
        ["North is already down"]
    );
    assert_eq!(w.events.demolish.len(), 1);
    w.events.demolish.clear();
    let out = step(&mut w, &[Command::new(blow(NORTH))]);
    assert!(
        out.events
            .contains(&PresentationEvent::Demolished { target: NORTH })
    );
    assert_eq!(reason(&mut w, blow(NORTH)), "North is already down");
}

#[test]
fn blowing_in_prep_is_too_early() {
    let mut w = prep_world();
    assert_eq!(
        reason(&mut w, Order::Blow { bridge: NORTH }),
        "The assault hasn't started"
    );
}

#[test]
fn once_the_battle_is_over_every_order_is_rejected() {
    let mut w = world();
    let s = refs(&w);
    w.phase = Phase::Resolved {
        since: crate::core::clock::Tick(0),
        at: crate::core::clock::Tick(10),
        outcome: Outcome::Won {
            reason: WinReason::Held,
        },
    };
    for order in [
        wire(s[0], NORTH),
        Order::Blow { bridge: NORTH },
        Order::StartAssault,
        Order::DebugDemolish { target: NORTH },
        Order::Advance {
            squad: s[1],
            to: at(10.0, 10.0),
        },
    ] {
        assert_eq!(reason(&mut w, order), "The battle is over");
    }
}
