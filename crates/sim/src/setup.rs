//! `Setup`: everything a simulation starts from, besides the map and the seed.
//!
//! The stand-in for `(content, mission)`: population and wander tuning, loaded from
//! `content/debug/wander.json`. The battlefield's size comes from the map. M3 adds
//! `Content`, M6 turns this into `MissionSetup`.

use std::fmt;

use serde::Deserialize;

use crate::behavior::WanderTuning;
use crate::core::math::{Bounds, Scalar};
use crate::forces::Population;
use crate::map::MapProblem;
use crate::movement::SeparationTuning;

/// The most agents a setup may ask for (the slice targets 3,000; the engine aims for 10,000).
pub const MAX_AGENTS: u32 = 20_000;

/// The most spatial-hash cells a setup may create, so a tiny cell size can't exhaust memory.
const MAX_SPATIAL_CELLS: Scalar = 4_000_000.0;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Setup {
    pub population: Population,
    pub wander: WanderTuning,
    pub separation: SeparationTuning,
    /// Cell size of the spatial hash (m). At least the separation radius.
    pub spatial_cell_size: Scalar,
}

/// Why a simulation couldn't start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SetupError {
    Setup(FieldError),
    Map(Vec<MapProblem>),
}

/// A setup value that's wrong, and what's wrong with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldError {
    pub field: &'static str,
    pub problem: String,
}

impl fmt::Display for SetupError {
    /// One problem per line, so the message is readable as it is.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SetupError::Setup(e) => write!(f, "setup.{}: {}", e.field, e.problem),
            SetupError::Map(problems) => {
                for (i, p) in problems.iter().enumerate() {
                    if i > 0 {
                        writeln!(f)?;
                    }
                    write!(f, "{p}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for SetupError {}

impl Setup {
    /// Checks every value; `bounds` is the map's size, which sizes the spatial hash.
    pub fn validate(&self, bounds: Bounds) -> Result<(), FieldError> {
        if self.population.count > MAX_AGENTS {
            return Err(FieldError {
                field: "population.count",
                problem: format!(
                    "{} is more than the maximum of {MAX_AGENTS}",
                    self.population.count
                ),
            });
        }
        non_negative("wander.speed", self.wander.speed)?;
        non_negative("wander.turnRate", self.wander.turn_rate)?;
        non_negative("wander.edgeMargin", self.wander.edge_margin)?;
        non_negative("separation.radius", self.separation.radius)?;
        non_negative("separation.strength", self.separation.strength)?;
        positive("spatialCellSize", self.spatial_cell_size)?;
        if self.spatial_cell_size < self.separation.radius {
            return Err(FieldError {
                field: "spatialCellSize",
                problem: format!(
                    "{} is smaller than separation.radius ({})",
                    self.spatial_cell_size, self.separation.radius
                ),
            });
        }
        let cells = (bounds.width / self.spatial_cell_size).ceil()
            * (bounds.height / self.spatial_cell_size).ceil();
        if cells > MAX_SPATIAL_CELLS {
            return Err(FieldError {
                field: "spatialCellSize",
                problem: format!("{} makes the spatial hash too fine", self.spatial_cell_size),
            });
        }
        Ok(())
    }
}

fn positive(field: &'static str, v: Scalar) -> Result<(), FieldError> {
    if v.is_finite() && v > 0.0 {
        Ok(())
    } else {
        Err(FieldError {
            field,
            problem: format!("must be a positive number, got {v}"),
        })
    }
}

fn non_negative(field: &'static str, v: Scalar) -> Result<(), FieldError> {
    if v.is_finite() && v >= 0.0 {
        Ok(())
    } else {
        Err(FieldError {
            field,
            problem: format!("must be zero or more, got {v}"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MapSubject;
    use crate::testing::wander_setup;

    const BOUNDS: Bounds = Bounds {
        width: 640.0,
        height: 400.0,
    };

    #[test]
    fn the_debug_setup_parses_and_is_valid() {
        let setup = wander_setup();
        assert_eq!(setup.population.count, 3000);
        assert_eq!(setup.validate(BOUNDS), Ok(()));
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let json = include_str!("../../../content/debug/wander.json")
            .replace("\"population\"", "\"populace\"");
        assert!(serde_json::from_str::<Setup>(&json).is_err());
        let with_bounds = include_str!("../../../content/debug/wander.json").replacen(
            '{',
            r#"{ "bounds": { "width": 1, "height": 1 },"#,
            1,
        );
        assert!(serde_json::from_str::<Setup>(&with_bounds).is_err());
    }

    #[test]
    fn errors_name_the_field() {
        let mut setup = wander_setup();
        setup.population.count = MAX_AGENTS + 1;
        let err = SetupError::Setup(setup.validate(BOUNDS).unwrap_err());
        assert_eq!(
            err.to_string(),
            "setup.population.count: 20001 is more than the maximum of 20000"
        );

        let mut setup = wander_setup();
        setup.wander.speed = Scalar::NAN;
        assert_eq!(setup.validate(BOUNDS).unwrap_err().field, "wander.speed");

        let mut setup = wander_setup();
        setup.spatial_cell_size = setup.separation.radius / 2.0;
        assert_eq!(setup.validate(BOUNDS).unwrap_err().field, "spatialCellSize");

        let mut setup = wander_setup();
        setup.spatial_cell_size = 0.01;
        setup.separation.radius = 0.0;
        assert_eq!(setup.validate(BOUNDS).unwrap_err().field, "spatialCellSize");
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
