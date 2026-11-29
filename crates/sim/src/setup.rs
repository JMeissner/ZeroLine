//! `Setup`: the scenario a simulation starts from, besides content, map and seed: groups of
//! squads, where they stand and what they're told. Loaded from `content/debug/*.json`; M6
//! turns it into `MissionSetup`.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::content::{Content, ContentProblem};
use crate::core::math::Vec2;
use crate::forces::{Side, SquadOrder};
use crate::map::{Map, MapProblem};

/// The most agents a setup may ask for (the slice targets 3,000; the engine aims for 10,000).
pub const MAX_AGENTS: u32 = 20_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Setup {
    pub squads: Vec<SquadGroup>,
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
    /// Checks every group against the content and the map. Whether there's room to spawn
    /// a group is checked while spawning (`forces::spawn_groups`).
    pub fn validate(&self, content: &Content, map: &Map) -> Result<(), FieldError> {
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
            if let SquadOrder::MoveTo { to } = group.order
                && map.ground_kind_at(to).is_none()
            {
                return Err(FieldError::group(
                    i,
                    "order.to",
                    format!("({}, {}) is outside the map", to.x, to.y),
                ));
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
    use crate::testing::{TestMap, group, river_crossing, shipped_content};

    fn map() -> Map {
        Map::load(&TestMap::rows(&["....~~....", "....~~...."]).build()).unwrap()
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

        s.squads[1] = group("rifle_squad", vec2(1.0, 1.0), MAX_AGENTS);
        assert_eq!(
            error(&s),
            "setup.squads: 200010 agents is more than the maximum of 20000"
        );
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
