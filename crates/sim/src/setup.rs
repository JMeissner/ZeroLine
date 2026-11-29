//! `Setup`: everything a simulation starts from, besides the seed.
//!
//! M1's stand-in for `(content, map, mission)`: bounds, population and wander tuning,
//! loaded from `content/debug/wander.json`. M2 adds `MapDef`, M3 adds `Content`,
//! M6 turns this into `MissionSetup`.

use std::fmt;

use serde::Deserialize;

use crate::behavior::WanderTuning;
use crate::core::math::{Bounds, Scalar};
use crate::forces::Population;
use crate::movement::SeparationTuning;

/// The most agents a setup may ask for (the slice targets 3,000; the engine aims for 10,000).
pub const MAX_AGENTS: u32 = 20_000;

/// The most spatial-hash cells a setup may create, so a tiny cell size can't exhaust memory.
const MAX_SPATIAL_CELLS: Scalar = 4_000_000.0;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Setup {
    pub bounds: Bounds,
    pub population: Population,
    pub wander: WanderTuning,
    pub separation: SeparationTuning,
    /// Cell size of the spatial hash (m). At least the separation radius.
    pub spatial_cell_size: Scalar,
}

/// Why a setup was rejected: which value, and what's wrong with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupError {
    pub field: &'static str,
    pub problem: String,
}

impl fmt::Display for SetupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "setup.{}: {}", self.field, self.problem)
    }
}

impl std::error::Error for SetupError {}

impl Setup {
    pub fn validate(&self) -> Result<(), SetupError> {
        positive("bounds.width", self.bounds.width)?;
        positive("bounds.height", self.bounds.height)?;
        if self.population.count > MAX_AGENTS {
            return Err(SetupError {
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
            return Err(SetupError {
                field: "spatialCellSize",
                problem: format!(
                    "{} is smaller than separation.radius ({})",
                    self.spatial_cell_size, self.separation.radius
                ),
            });
        }
        let cells = (self.bounds.width / self.spatial_cell_size).ceil()
            * (self.bounds.height / self.spatial_cell_size).ceil();
        if cells > MAX_SPATIAL_CELLS {
            return Err(SetupError {
                field: "spatialCellSize",
                problem: format!("{} makes the spatial hash too fine", self.spatial_cell_size),
            });
        }
        Ok(())
    }
}

fn positive(field: &'static str, v: Scalar) -> Result<(), SetupError> {
    if v.is_finite() && v > 0.0 {
        Ok(())
    } else {
        Err(SetupError {
            field,
            problem: format!("must be a positive number, got {v}"),
        })
    }
}

fn non_negative(field: &'static str, v: Scalar) -> Result<(), SetupError> {
    if v.is_finite() && v >= 0.0 {
        Ok(())
    } else {
        Err(SetupError {
            field,
            problem: format!("must be zero or more, got {v}"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::wander_setup;

    #[test]
    fn the_debug_setup_parses_and_is_valid() {
        let setup = wander_setup();
        assert_eq!(setup.population.count, 3000);
        assert_eq!(setup.validate(), Ok(()));
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let json =
            include_str!("../../../content/debug/wander.json").replace("\"bounds\"", "\"bonds\"");
        assert!(serde_json::from_str::<Setup>(&json).is_err());
    }

    #[test]
    fn errors_name_the_field() {
        let mut setup = wander_setup();
        setup.bounds.width = 0.0;
        assert_eq!(setup.validate().unwrap_err().field, "bounds.width");

        let mut setup = wander_setup();
        setup.population.count = MAX_AGENTS + 1;
        let err = setup.validate().unwrap_err();
        assert_eq!(
            err.to_string(),
            "setup.population.count: 20001 is more than the maximum of 20000"
        );

        let mut setup = wander_setup();
        setup.wander.speed = Scalar::NAN;
        assert_eq!(setup.validate().unwrap_err().field, "wander.speed");

        let mut setup = wander_setup();
        setup.spatial_cell_size = setup.separation.radius / 2.0;
        assert_eq!(setup.validate().unwrap_err().field, "spatialCellSize");

        let mut setup = wander_setup();
        setup.spatial_cell_size = 0.01;
        setup.separation.radius = 0.0;
        assert_eq!(setup.validate().unwrap_err().field, "spatialCellSize");
    }
}
