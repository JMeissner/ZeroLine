//! Orders: turns `Command`s into changes. The only writer of squad orders; demolition is
//! requested from `map::demolish` with a `Demolish` event. Every command that can't be
//! applied comes back as `CommandRejected`, with a reason; nothing fails silently.

mod command;

pub use command::{Command, Order, PlayerId, ScheduledCommand, due};

use crate::content::{Content, Unit};
use crate::core::events::{Demolish, EventQueue};
use crate::core::ids::DestructibleId;
use crate::core::math::Vec2;
use crate::forces::{SquadOrder, SquadRef, Squads};
use crate::map::{DestructibleKind, DestructibleState, Map};
use crate::output::PresentationEvent;
use crate::world::Events;

/// How many players there are. The slice has one.
const PLAYERS: u8 = 1;

/// Applies `commands` in order.
pub fn apply(
    commands: &[Command],
    content: &Content,
    map: &Map,
    squads: &mut Squads,
    events: &mut Events,
) {
    for command in commands {
        if let Err(reason) = apply_one(command, content, map, squads, &mut events.demolish) {
            events.out.push(PresentationEvent::CommandRejected {
                reason,
                command: command.clone(),
            });
        }
    }
}

fn apply_one(
    command: &Command,
    content: &Content,
    map: &Map,
    squads: &mut Squads,
    demolish: &mut EventQueue<Demolish>,
) -> Result<(), String> {
    if command.player.0 >= PLAYERS {
        return Err(format!("unknown player {}", command.player.0));
    }
    match command.order {
        Order::DebugMoveSquad { squad, to } => {
            move_to(squad, to, content, map, squads, |to| SquadOrder::MoveTo {
                to,
            })?;
        }
        Order::DebugAssault { squad, to } => {
            move_to(squad, to, content, map, squads, |to| SquadOrder::Assault {
                to,
            })?;
        }
        Order::DebugGarrison { squad, building } => {
            let id = squads.find(squad).ok_or("no such squad")?;
            let squad = squads.get_mut(id).expect("found above");
            can_garrison(content.unit(squad.unit), building, map)?;
            squad.order = SquadOrder::Garrison { building };
        }
        Order::DebugDemolish { target } => {
            let d = map
                .find_destructible(target)
                .ok_or_else(|| format!("no such destructible: {}", target.0))?;
            let requested = demolish.iter().any(|r| r.target == target);
            if d.state == DestructibleState::Destroyed || requested {
                return Err(format!("{} is already destroyed", d.name));
            }
            demolish.push(Demolish { target });
        }
    }
    Ok(())
}

/// Orders `squad` to a point: `to` must be on ground its class can enter.
fn move_to(
    squad: SquadRef,
    to: Vec2,
    content: &Content,
    map: &Map,
    squads: &mut Squads,
    order: impl FnOnce(Vec2) -> SquadOrder,
) -> Result<(), String> {
    let id = squads.find(squad).ok_or("no such squad")?;
    let kind = map
        .ground_kind_at(to)
        .ok_or("the target is outside the map")?;
    let squad = squads.get_mut(id).expect("found above");
    let unit = content.unit(squad.unit);
    if !content.class(unit.movement).passable(kind) {
        return Err(format!("{} can't go there: {}", unit.name, kind.name()));
    }
    squad.order = order(to);
    Ok(())
}

/// Whether `unit` may be ordered into `building`: it must be a standing building, and the
/// unit one that garrisons. A full building, or one the enemy holds, is fine: the soldiers
/// who find no seat wait outside.
pub fn can_garrison(unit: &Unit, building: DestructibleId, map: &Map) -> Result<(), String> {
    let d = map
        .find_destructible(building)
        .ok_or_else(|| format!("no such building: {}", building.0))?;
    if !matches!(d.kind, DestructibleKind::Building { .. }) {
        return Err(format!("{} is not a building", d.name));
    }
    if d.state == DestructibleState::Destroyed {
        return Err(format!("{} is destroyed", d.name));
    }
    if !unit.garrison {
        return Err(format!("{} can't garrison", unit.name));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::ids::DestructibleId;
    use crate::core::math::{Vec2, vec2};
    use crate::forces::{Side, SquadRef};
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
        w.forces
            .squads
            .iter()
            .map(|(id, _)| SquadRef::of(id))
            .collect()
    }

    fn rejections(w: &mut World, commands: &[Command]) -> Vec<String> {
        apply(
            commands,
            &w.content,
            &w.map,
            &mut w.forces.squads,
            &mut w.events,
        );
        w.events
            .out
            .drain()
            .map(|e| match e {
                PresentationEvent::CommandRejected { reason, .. } => reason,
                other => panic!("unexpected {other:?}"),
            })
            .collect()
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
        let [soldier, jeep] = refs(&w)[..] else {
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
        let _ = jeep;
    }

    #[test]
    fn each_rejection_has_a_reason() {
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
        apply(
            std::slice::from_ref(&command),
            &w.content,
            &w.map,
            &mut w.forces.squads,
            &mut w.events,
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
}
