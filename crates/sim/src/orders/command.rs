//! `Command`: the simulation's only input. JSON across the boundary, tagged by `kind`.

use serde::{Deserialize, Serialize};

use crate::core::grid::Cell;
use crate::core::ids::{AbilityDefId, DestructibleId, StructureDefId, UnitDefId};
use crate::core::math::Vec2;
use crate::forces::{SquadRef, ZoneApproach};
use crate::map::{CellArea, StructureRef};
use crate::zones::ZoneRef;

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

/// What a command asks for. The player's orders act on the player's side only, and some
/// only in prep (`orders::apply` checks the phase, the side and the budget). Debug orders
/// may target either side's squads, in every phase.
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
    /// Send an own squad to a point (m): it advances, stopping to fight on contact. In prep
    /// only inside the deployment area.
    Advance { squad: SquadRef, to: Vec2 },
    /// Send an own squad through fire to a point (m), without stopping. In prep only inside
    /// the deployment area.
    Assault { squad: SquadRef, to: Vec2 },
    /// Buy a squad of `unit` and send it to `to`. Prep only.
    Deploy { unit: UnitDefId, to: Place },
    /// Buy a squad of `unit` with Supplies and send it to `to`: it appears at the side's base
    /// and goes there. In the assault only.
    Recruit { unit: UnitDefId, to: Place },
    /// Send an own squad to hold a zone or into a building.
    Send { squad: SquadRef, to: Place },
    /// Send an own squad that holds a zone to a point (m), and its zone with it: the only
    /// holder moves the zone, a squad sharing one gets its own. It goes the `approach` way.
    Relocate {
        squad: SquadRef,
        to: Vec2,
        approach: ZoneApproach,
    },
    /// Sell an own squad back, for its full cost. Prep only.
    Withdraw { squad: SquadRef },
    /// Erase an own zone. In prep its squads are sold back; in the assault they hold where
    /// they stand.
    EraseZone { zone: ZoneRef },
    /// Buy a structure and lay it out: a fixed shape as a piece, a line between two cells,
    /// paid per cell of length and standing as pieces. Prep only.
    Build {
        structure: StructureDefId,
        layout: Layout,
    },
    /// Sell an own structure back (one piece of a line), for what it cost, in prep; in the
    /// assault, give up an own site not yet built (nothing comes back).
    RemoveStructure { structure: StructureRef },
    /// Lay out a line of a structure for an own squad of engineers to build, and send them to
    /// it. In the assault only; free, but it takes them time.
    Construct {
        squad: SquadRef,
        structure: StructureDefId,
        layout: Layout,
    },
    /// Send an own squad of engineers to build on at an own site. In the assault only.
    Work { squad: SquadRef, site: StructureRef },
    /// End prep: the attack comes.
    StartAssault,
    /// Call in an ability at `target`. In the assault only.
    UseAbility {
        ability: AbilityDefId,
        target: Target,
    },
    /// Send an own squad of engineers to wire a bridge. Work counts only in the assault.
    Wire {
        squad: SquadRef,
        bridge: DestructibleId,
    },
    /// Blow a bridge the side has wired. In the assault only.
    Blow { bridge: DestructibleId },
}

/// How a structure is laid out on the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum Layout {
    /// A fixed shape with its top-left cell at `at`, turned 90° if `turned`.
    Piece { at: Cell, turned: bool },
    /// A line from the cell `from` to the cell `to`, at any angle.
    Line { from: Cell, to: Cell },
}

/// Where an ability is aimed: a point (an area ability), a line (a start and a point it
/// heads toward; the length is the ability's), or a lift (an own squad, and the spot to fly it
/// to; plan M22).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum Target {
    Point { at: Vec2 },
    Line { from: Vec2, toward: Vec2 },
    Lift { squad: SquadRef, to: Vec2 },
}

/// Where a squad is sent.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum Place {
    /// An existing own zone.
    Zone { zone: ZoneRef },
    /// Draws a new zone and sends the squad into it (one drag, one command).
    NewZone { area: CellArea },
    /// To a point (m), to hold there.
    Point { at: Vec2 },
    /// Into a building.
    Building { building: DestructibleId },
    /// At the point `at` (m), facing `toward`: an emplaced gun, which stays there.
    Emplacement { at: Vec2, toward: Vec2 },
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
    fn the_river_town_demo_command_log_parses() {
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

    #[test]
    fn the_player_orders_are_tagged_json() {
        let deploy: Order = serde_json::from_str(
            r#"{ "kind": "deploy", "unit": 1, "to": { "kind": "newZone", "area": { "x": 1, "y": 2, "width": 10, "height": 2 } } }"#,
        )
        .unwrap();
        assert_eq!(
            deploy,
            Order::Deploy {
                unit: UnitDefId(1),
                to: Place::NewZone {
                    area: CellArea {
                        x: 1,
                        y: 2,
                        width: 10,
                        height: 2
                    }
                }
            }
        );
        let build: Order = serde_json::from_str(
            r#"{ "kind": "build", "structure": 0, "layout": { "kind": "line", "from": { "x": 3, "y": 4 }, "to": { "x": 9, "y": 1 } } }"#,
        )
        .unwrap();
        assert_eq!(
            build,
            Order::Build {
                structure: StructureDefId(0),
                layout: Layout::Line {
                    from: Cell { x: 3, y: 4 },
                    to: Cell { x: 9, y: 1 }
                }
            }
        );
        let barrage: Order = serde_json::from_str(
            r#"{ "kind": "useAbility", "ability": 0, "target": { "kind": "point", "at": { "x": 1, "y": 2 } } }"#,
        )
        .unwrap();
        assert_eq!(
            barrage,
            Order::UseAbility {
                ability: AbilityDefId(0),
                target: Target::Point {
                    at: crate::core::math::vec2(1.0, 2.0)
                }
            }
        );
        let start: Order = serde_json::from_str(r#"{ "kind": "startAssault" }"#).unwrap();
        assert_eq!(start, Order::StartAssault);
        let assault: Order = serde_json::from_str(
            r#"{ "kind": "assault", "squad": { "index": 3, "version": 1 }, "to": { "x": 1, "y": 2 } }"#,
        )
        .unwrap();
        assert_eq!(
            assault,
            Order::Assault {
                squad: SquadRef {
                    index: 3,
                    version: 1
                },
                to: crate::core::math::vec2(1.0, 2.0)
            }
        );
    }
}
