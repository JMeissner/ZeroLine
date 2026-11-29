//! `Command`: the simulation's only input. JSON across the boundary, tagged by `kind`.

use serde::{Deserialize, Serialize};

use crate::core::ids::DestructibleId;
use crate::core::math::Vec2;
use crate::forces::SquadRef;

/// Who sent a command. The slice has one player, `PlayerId(0)`; co-op adds more (§8).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct PlayerId(pub u8);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Command {
    pub player: PlayerId,
    pub order: Order,
}

/// What a command asks for. M3 has only debug orders; M6's phase rules decide when
/// they're allowed. Debug orders may target either side's squads.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum Order {
    /// Send a squad to a point (m): it advances, stopping to fight on contact.
    DebugMoveSquad { squad: SquadRef, to: Vec2 },
    /// Send a squad through fire to a point (m), without stopping.
    DebugAssault { squad: SquadRef, to: Vec2 },
    /// Send a squad into a building.
    DebugGarrison {
        squad: SquadRef,
        building: DestructibleId,
    },
    /// Blow up a bridge or building.
    DebugDemolish { target: DestructibleId },
}

/// One entry of a command log: apply `command` in the step that starts at `tick`.
/// A replay is seed + content + map + setup + command log.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScheduledCommand {
    pub tick: u32,
    pub command: Command,
}

impl Command {
    /// A command from the slice's only player.
    pub fn new(order: Order) -> Command {
        Command {
            player: PlayerId(0),
            order,
        }
    }
}

/// The commands of `log` due in the step that starts at `tick`, in log order.
pub fn due(log: &[ScheduledCommand], tick: u32) -> Vec<Command> {
    log.iter()
        .filter(|c| c.tick == tick)
        .map(|c| c.command.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::math::vec2;

    #[test]
    fn commands_are_tagged_json() {
        let json = r#"{ "player": 0, "order": { "kind": "debugMoveSquad", "squad": { "index": 1, "version": 1 }, "to": { "x": 10, "y": 20.5 } } }"#;
        let command: Command = serde_json::from_str(json).unwrap();
        assert_eq!(
            command,
            Command::new(Order::DebugMoveSquad {
                squad: SquadRef {
                    index: 1,
                    version: 1
                },
                to: vec2(10.0, 20.5)
            })
        );
        let blow: Command = serde_json::from_str(
            r#"{ "player": 0, "order": { "kind": "debugDemolish", "target": 1 } }"#,
        )
        .unwrap();
        assert_eq!(
            blow.order,
            Order::DebugDemolish {
                target: DestructibleId(1)
            }
        );
    }

    #[test]
    fn the_demo_command_log_parses() {
        let log: Vec<ScheduledCommand> = serde_json::from_str(include_str!(
            "../../../../content/debug/river-crossing.commands.json"
        ))
        .unwrap();
        assert_eq!(log.len(), 5);
        assert_eq!(due(&log, 400).len(), 1);
        assert!(matches!(
            due(&log, 100)[0].order,
            Order::DebugGarrison { .. }
        ));
        assert_eq!(due(&log, 401), []);
    }
}
