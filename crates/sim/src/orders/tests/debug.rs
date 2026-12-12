//! The debug orders: they act on either side's squads, in every phase.

use super::rejections;
use crate::core::events::Demolish;
use crate::core::ids::DestructibleId;
use crate::core::math::{Vec2, vec2};
use crate::forces::{Side, SquadOrder, SquadRef};
use crate::orders::{Command, Order, PlayerId, Reads, Writes, apply};
use crate::output::PresentationEvent;
use crate::testing::{TestMap, TestWorld, at, rect};
use crate::world::World;

fn world() -> World {
    let map = TestMap::rows(&["..~~..", "..~~..", "..ff..", "......"])
        .bridge("North bridge", rect(1, 0, 4, 1))
        .building("Shed", rect(5, 3, 1, 1), 2);
    TestWorld::new()
        .map(map)
        .squad("soldier", Side::Attacker, SquadOrder::Hold, &[at(1.0, 5.0)])
        .squad("jeep", Side::Defender, SquadOrder::Hold, &[at(11.0, 5.0)])
        .build()
}

fn refs(w: &World) -> Vec<SquadRef> {
    super::refs(w)
}

fn move_squad(squad: SquadRef, to: Vec2) -> Command {
    Command::new(Order::DebugMoveSquad { squad, to })
}

fn blow(target: u16) -> Command {
    Command::new(Order::DebugDemolish {
        target: DestructibleId(target),
    })
}

#[test]
fn a_valid_move_changes_exactly_one_squad() {
    let mut w = world();
    let [soldier, _] = refs(&w)[..] else {
        unreachable!()
    };
    assert_eq!(
        rejections(&mut w, &[move_squad(soldier, at(9.0, 7.0))]),
        [] as [String; 0]
    );
    let orders: Vec<SquadOrder> = w.forces.squads.iter().map(|(_, s)| s.order).collect();
    assert_eq!(
        orders,
        [SquadOrder::MoveTo { to: at(9.0, 7.0) }, SquadOrder::Hold]
    );
}

#[test]
fn each_debug_rejection_has_a_reason() {
    let mut w = world();
    let [soldier, jeep] = refs(&w)[..] else {
        unreachable!()
    };
    let mut wrong_player = move_squad(soldier, at(1.0, 1.0));
    wrong_player.player = PlayerId(3);
    let stale = SquadRef {
        version: soldier.version + 2,
        ..soldier
    };
    let reasons = rejections(
        &mut w,
        &[
            wrong_player,
            move_squad(stale, at(1.0, 1.0)),
            move_squad(soldier, at(12.5, 1.0)),
            move_squad(soldier, vec2(f32::NAN, 1.0)),
            move_squad(jeep, at(5.0, 5.0)),
            move_squad(soldier, at(5.0, 3.0)),
            blow(17),
            blow(0),
            blow(0),
        ],
    );
    assert_eq!(
        reasons,
        [
            "unknown player 3",
            "no such squad",
            "the target is outside the map",
            "the target is outside the map",
            "Jeep can't go there: ford",
            "Soldier can't go there: water",
            "no such destructible: 17",
            "North bridge is already destroyed",
        ]
    );
    assert_eq!(w.events.demolish.len(), 1);
    assert!(
        w.forces
            .squads
            .iter()
            .all(|(_, s)| s.order == SquadOrder::Hold)
    );
}

#[test]
fn assault_and_garrison_orders() {
    let mut w = world();
    let [soldier, jeep] = refs(&w)[..] else {
        unreachable!()
    };
    let garrison = |squad, building| {
        Command::new(Order::DebugGarrison {
            squad,
            building: DestructibleId(building),
        })
    };
    let assault = Command::new(Order::DebugAssault {
        squad: soldier,
        to: at(9.0, 7.0),
    });
    assert_eq!(rejections(&mut w, &[assault]), [] as [String; 0]);
    let first = w.forces.squads.iter().next().unwrap().1.order;
    assert_eq!(first, SquadOrder::Assault { to: at(9.0, 7.0) });
    let reasons = rejections(
        &mut w,
        &[
            garrison(soldier, 0),
            garrison(soldier, 7),
            garrison(jeep, 1),
            garrison(soldier, 1),
        ],
    );
    assert_eq!(
        reasons,
        [
            "North bridge is not a building",
            "no such building: 7",
            "Jeep can't garrison",
        ]
    );
    let first = w.forces.squads.iter().next().unwrap().1.order;
    assert_eq!(
        first,
        SquadOrder::Garrison {
            building: DestructibleId(1)
        }
    );
    // Destroyed.
    w.events.demolish.push(Demolish {
        target: DestructibleId(1),
    });
    crate::map::demolish(
        &mut w.map,
        &w.content,
        &w.events.demolish,
        &mut w.events.map_changed,
        &mut w.events.explosions,
        &mut w.events.collapses,
        &mut w.events.out,
    );
    w.events.out.clear();
    assert_eq!(
        rejections(&mut w, &[garrison(soldier, 1)]),
        ["Shed is destroyed"]
    );
}

#[test]
fn rejections_carry_the_command() {
    let mut w = world();
    let command = blow(9);
    rejections(&mut w, &[]);
    apply(
        std::slice::from_ref(&command),
        w.mission.player,
        &Reads {
            content: &w.content,
            map: &w.map,
            mission: &w.mission,
            phase: w.phase,
            abilities: &w.abilities,
            momentum: w.territory.momentum(),
            charges: &w.charges,
            clock: w.clock,
            rosters: &w.rosters,
            territory: &w.territory,
        },
        &mut Writes {
            squads: &mut w.forces.squads,
            zones: &mut w.zones,
            supplies: &mut w.supplies,
            events: &mut w.events,
        },
    );
    let events: Vec<_> = w.events.out.drain().collect();
    assert_eq!(
        events,
        [PresentationEvent::CommandRejected {
            reason: "no such destructible: 9".into(),
            command
        }]
    );
}
