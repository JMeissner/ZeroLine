//! A mission that starts in prep, checked: the budget, where the player deploys, what's for
//! sale and at most how much of it.

use std::collections::BTreeMap;

use super::no_supplies;
use crate::content::Content;
use crate::core::clock::Duration;
use crate::core::grid::Grid;
use crate::core::ids::{SectorId, StructureDefId, UnitDefId};
use crate::core::math::Vec2;
use crate::forces::{PerSide, Side};
use crate::map::Map;
use crate::mission::{CommanderKind, Mission, Phase};
use crate::setup::{FieldError, MAX_BUDGET, Prep};

/// The mission of a setup that starts in prep, its names resolved; what the rest of the setup
/// says comes with `MissionSetup::resolve`.
pub(super) fn mission(
    player: Side,
    home: PerSide<Vec2>,
    prep: &Prep,
    content: &Content,
    map: &Map,
) -> Result<Mission, FieldError> {
    if prep.budget > MAX_BUDGET {
        return Err(FieldError::new(
            "start.budget",
            format!("must be at most {MAX_BUDGET}, got {}", prep.budget),
        ));
    }
    if prep.deploy.is_empty() {
        return Err(FieldError::new("start.deploy", "name at least one sector"));
    }
    let mut deploy_sectors: Vec<SectorId> = Vec::new();
    for (i, name) in prep.deploy.iter().enumerate() {
        let Some((id, _)) = map.sectors.iter().find(|(_, s)| s.name == *name) else {
            return Err(FieldError::new(
                format!("start.deploy[{i}]"),
                format!("no sector named \"{name}\""),
            ));
        };
        deploy_sectors.push(id);
    }
    let mut units: Vec<UnitDefId> = Vec::new();
    for (i, id) in prep.units.iter().enumerate() {
        let unit = content.unit_id(id).ok_or_else(|| {
            FieldError::new(
                format!("start.units[{i}]"),
                format!("unknown unit \"{id}\""),
            )
        })?;
        units.push(unit);
    }
    let mut structures: Vec<StructureDefId> = Vec::new();
    for (i, id) in prep.structures.iter().enumerate() {
        let s = content.structure_id(id).ok_or_else(|| {
            FieldError::new(
                format!("start.structures[{i}]"),
                format!("unknown structure \"{id}\""),
            )
        })?;
        if content.structure(s).base == Some(crate::content::BaseDef::Command) {
            return Err(FieldError::new(
                format!("start.structures[{i}]"),
                format!("{id} isn't for sale: the mission places it (commandPost)"),
            ));
        }
        structures.push(s);
    }
    let (unit_limits, limits) = limits(&prep.limits, &units, &structures, content)?;
    let grid = map.sectors.grid();
    let cells = grid
        .as_slice()
        .iter()
        .map(|s| deploy_sectors.contains(s))
        .collect();
    Ok(Mission {
        player,
        opens: Phase::Prep,
        budget: prep.budget,
        deploy: Grid::from_cells(grid.width(), grid.height(), grid.cell_size(), cells),
        deploy_sectors,
        units,
        limits,
        unit_limits,
        command_post: None,
        supplies: no_supplies(),
        structures,
        home,
        starting: PerSide {
            defender: Vec::new(),
            attacker: Vec::new(),
        },
        waves: Vec::new(),
        interval: Duration(0),
        fronts: Vec::new(),
        commander: CommanderKind::Scripted,
        abilities: PerSide {
            defender: crate::mission::SideAbilities::default(),
            attacker: crate::mission::SideAbilities::default(),
        },
        briefing: None,
        objective: None,
    })
}

/// The limits of the units and of the structures for sale, each in the order sold.
type Limits = (Vec<(UnitDefId, u32)>, Vec<(StructureDefId, u32)>);

/// The prep's limits, resolved: each names a unit for sale, or a structure for sale of one
/// piece (a limit counts pieces), and at least one of it (what the player may not have isn't
/// sold).
fn limits(
    limits: &BTreeMap<String, u32>,
    units: &[UnitDefId],
    sold: &[StructureDefId],
    content: &Content,
) -> Result<Limits, FieldError> {
    let at_least_one = |field: &str, most: u32, list: &str| {
        if most == 0 {
            return Err(FieldError::new(
                field,
                format!("must be at least 1 (to sell none, leave it out of {list})"),
            ));
        }
        Ok(())
    };
    for (id, &most) in limits {
        let field = format!("start.limits.{id}");
        if let Some(u) = content.unit_id(id) {
            if !units.contains(&u) {
                return Err(FieldError::new(
                    field,
                    format!("{id} isn't for sale: add it to start.units"),
                ));
            }
            at_least_one(&field, most, "start.units")?;
            continue;
        }
        let Some(s) = content.structure_id(id) else {
            return Err(FieldError::new(
                field,
                format!("unknown unit or structure \"{id}\""),
            ));
        };
        if !sold.contains(&s) {
            return Err(FieldError::new(
                field,
                format!("{id} isn't for sale: add it to start.structures"),
            ));
        }
        if matches!(
            content.structure(s).shape,
            crate::content::StructureShape::Line { .. }
        ) {
            return Err(FieldError::new(
                field,
                format!("{id} is a line: only a structure of one piece can have a limit"),
            ));
        }
        at_least_one(&field, most, "start.structures")?;
    }
    Ok((
        units
            .iter()
            .filter_map(|&u| limits.get(&content.unit(u).id).map(|&most| (u, most)))
            .collect(),
        sold.iter()
            .filter_map(|&s| limits.get(&content.structure(s).id).map(|&most| (s, most)))
            .collect(),
    ))
}
