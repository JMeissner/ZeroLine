//! `Setup`: the scenario a simulation starts from, besides content, map and seed: groups of
//! squads, where they stand and what they're told, and each side's rally point. Loaded from
//! `content/debug/*.json`; M6 turns it into `MissionSetup`.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::content::{Content, ContentProblem};
use crate::core::math::Vec2;
use crate::forces::{PerSide, Side, SquadOrder};
use crate::map::{Map, MapProblem};

/// The most agents a setup may ask for (the slice targets 3,000; the engine aims for 10,000).
pub const MAX_AGENTS: u32 = 20_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Setup {
    pub squads: Vec<SquadGroup>,
    /// Where each side's broken and falling-back squads go, m. On ground every movement
    /// class can enter. (M7 replaces it with rally points per sector.)
    pub rally: PerSide<Vec2>,
}

/// `count` squads of one unit, spawned around `at`, all with the same order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct SquadGroup {
    /// A unit `id` from `units.json`.
    pub unit: String,
    pub side: Side,
    /// Where the group is centered, m.
    pub at: Vec2,
    pub count: u32,
    #[serde(default)]
    pub order: SquadOrder,
}

/// Why a simulation couldn't start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SetupError {
    Content(Vec<ContentProblem>),
    Map(Vec<MapProblem>),
    Setup(FieldError),
}

/// A setup value that's wrong, and what's wrong with it. `field` is a path such as
/// `squads[2].unit`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldError {
    pub field: String,
    pub problem: String,
}

impl FieldError {
    pub fn group(index: usize, field: &str, problem: String) -> FieldError {
        FieldError {
            field: format!("squads[{index}].{field}"),
            problem,
        }
    }
}

impl fmt::Display for SetupError {
    /// One problem per line, so the message is readable as it is.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SetupError::Setup(e) => write!(f, "setup.{}: {}", e.field, e.problem),
            SetupError::Map(problems) => lines(f, problems),
            SetupError::Content(problems) => lines(f, problems),
        }
    }
}

fn lines<T: fmt::Display>(f: &mut fmt::Formatter<'_>, items: &[T]) -> fmt::Result {
    for (i, p) in items.iter().enumerate() {
        if i > 0 {
            writeln!(f)?;
        }
        write!(f, "{p}")?;
    }
    Ok(())
}

impl std::error::Error for SetupError {}

impl Setup {
    /// Checks every group and the rally points against the content and the map. Whether
    /// there's room to spawn a group is checked while spawning (`forces::spawn_groups`).
    pub fn validate(&self, content: &Content, map: &Map) -> Result<(), FieldError> {
        for side in Side::BOTH {
            let at = self.rally.get(side);
            let field = || format!("rally.{}", side.name());
            let Some(kind) = map.ground_kind_at(at) else {
                return Err(FieldError {
                    field: field(),
                    problem: format!("({}, {}) is outside the map", at.x, at.y),
                });
            };
            if let Some((_, class)) = content.classes().find(|(_, c)| !c.passable(kind)) {
                return Err(FieldError {
                    field: field(),
                    problem: format!("{} can't stand on {}", class.name, kind.name()),
                });
            }
        }
        let mut total: u64 = 0;
        for (i, group) in self.squads.iter().enumerate() {
            let Some(unit) = content.unit_id(&group.unit) else {
                return Err(FieldError::group(
                    i,
                    "unit",
                    format!("unknown unit \"{}\"", group.unit),
                ));
            };
            if group.count == 0 {
                return Err(FieldError::group(i, "count", "must be at least 1".into()));
            }
            let Some(kind) = map.ground_kind_at(group.at) else {
                return Err(FieldError::group(
                    i,
                    "at",
                    format!("({}, {}) is outside the map", group.at.x, group.at.y),
                ));
            };
            let class = content.class_of(unit);
            if !class.passable(kind) {
                return Err(FieldError::group(
                    i,
                    "at",
                    format!("{} can't stand on {}", class.name, kind.name()),
                ));
            }
            if let Some(to) = group.order.to()
                && map.ground_kind_at(to).is_none()
            {
                return Err(FieldError::group(
                    i,
                    "order.to",
                    format!("({}, {}) is outside the map", to.x, to.y),
                ));
            }
            if let SquadOrder::Garrison { building } = group.order {
                crate::orders::can_garrison(content.unit(unit), building, map)
                    .map_err(|problem| FieldError::group(i, "order.building", problem))?;
            }
            total += u64::from(group.count) * u64::from(content.unit(unit).squad_size);
        }
        if total > u64::from(MAX_AGENTS) {
            return Err(FieldError {
                field: "squads".into(),
                problem: format!("{total} agents is more than the maximum of {MAX_AGENTS}"),
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::math::vec2;
    use crate::map::MapSubject;
    use crate::testing::{RALLY, TestMap, group, river_crossing, shipped_content};

    fn map() -> Map {
        let rows = ["....~~....", "....~~ff.."];
        Map::load(
            &TestMap::rows(&rows)
                .building("Hut", crate::testing::rect(8, 0, 2, 1), 2)
                .build(),
        )
        .unwrap()
    }

    fn rally() -> PerSide<Vec2> {
        PerSide {
            defender: vec2(1.0, 1.0),
            attacker: vec2(19.0, 3.0),
        }
    }

    fn error(setup: &Setup) -> String {
        SetupError::Setup(setup.validate(&shipped_content(), &map()).unwrap_err()).to_string()
    }

    #[test]
    fn the_demo_scenario_parses_and_is_valid() {
        let setup = river_crossing();
        let content = shipped_content();
        let agents: u32 = setup
            .squads
            .iter()
            .map(|g| g.count * content.unit(content.unit_id(&g.unit).unwrap()).squad_size)
            .sum();
        assert_eq!(agents, 3000);
        let map = Map::load(&crate::testing::river_town()).unwrap();
        assert_eq!(setup.validate(&content, &map), Ok(()));
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let json = include_str!("../../../content/debug/river-crossing.json").replacen(
            "\"count\"",
            "\"number\"",
            1,
        );
        assert!(serde_json::from_str::<Setup>(&json).is_err());
    }

    #[test]
    fn the_order_defaults_to_hold() {
        let g: SquadGroup = serde_json::from_str(
            r#"{ "unit": "mg_team", "side": "defender", "at": { "x": 1, "y": 2 }, "count": 3 }"#,
        )
        .unwrap();
        assert_eq!(g.order, SquadOrder::Hold);
    }

    #[test]
    fn errors_name_the_group_and_field() {
        let mut s = Setup {
            squads: vec![
                group("rifle_squad", vec2(1.0, 1.0), 1),
                group("tank", vec2(1.0, 1.0), 1),
            ],
            rally: rally(),
        };
        assert_eq!(error(&s), "setup.squads[1].unit: unknown unit \"tank\"");

        s.squads[1] = group("rifle_squad", vec2(1.0, 1.0), 0);
        assert_eq!(error(&s), "setup.squads[1].count: must be at least 1");

        s.squads[1] = group("rifle_squad", vec2(25.0, 1.0), 1);
        assert_eq!(error(&s), "setup.squads[1].at: (25, 1) is outside the map");

        s.squads[1] = group("light_armor", vec2(9.0, 1.0), 1);
        assert_eq!(
            error(&s),
            "setup.squads[1].at: Vehicle can't stand on water"
        );

        s.squads[1].at = vec2(1.0, 1.0);
        s.squads[1].order = SquadOrder::MoveTo {
            to: vec2(-1.0, 0.0),
        };
        assert_eq!(
            error(&s),
            "setup.squads[1].order.to: (-1, 0) is outside the map"
        );

        s.squads[1].order = SquadOrder::Garrison {
            building: crate::core::ids::DestructibleId(0),
        };
        assert_eq!(
            error(&s),
            "setup.squads[1].order.building: Light armor can't garrison"
        );
        s.squads[1].unit = "rifle_squad".into();
        s.squads[1].order = SquadOrder::Garrison {
            building: crate::core::ids::DestructibleId(3),
        };
        assert_eq!(
            error(&s),
            "setup.squads[1].order.building: no such building: 3"
        );

        s.squads[1] = group("rifle_squad", vec2(1.0, 1.0), MAX_AGENTS);
        assert_eq!(
            error(&s),
            "setup.squads: 200010 agents is more than the maximum of 20000"
        );
    }

    #[test]
    fn rally_points_must_be_on_ground_everyone_can_enter() {
        let mut s = Setup {
            squads: vec![group("rifle_squad", vec2(1.0, 1.0), 1)],
            rally: rally(),
        };
        assert_eq!(s.validate(&shipped_content(), &map()), Ok(()));
        s.rally.attacker = vec2(13.0, 3.0);
        assert_eq!(
            error(&s),
            "setup.rally.attacker: Vehicle can't stand on ford"
        );
        s.rally.attacker = vec2(9.0, 1.0);
        assert_eq!(
            error(&s),
            "setup.rally.attacker: On foot can't stand on water"
        );
        s.rally.defender = vec2(-1.0, 1.0);
        assert_eq!(
            error(&s),
            "setup.rally.defender: (-1, 1) is outside the map"
        );
        let _ = RALLY;
    }

    #[test]
    fn map_errors_list_one_problem_per_line() {
        let err = SetupError::Map(vec![
            MapProblem::map("cellSize must be between 0.5 and 10, got 0".into()),
            MapProblem {
                subject: MapSubject::Entry("North road".into()),
                problem: "name is used twice".into(),
            },
        ]);
        assert_eq!(
            err.to_string(),
            "map: cellSize must be between 0.5 and 10, got 0\nentry \"North road\": name is used twice"
        );
    }
}
