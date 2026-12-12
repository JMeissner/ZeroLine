//! The mission's abilities (plan M9, Decision 1; plan M15): what each side may call in
//! during the assault, the assets the mission gives it, the air entries its planes fly
//! from, and, if it has one, its income of command points.
//!
//! An ability cast from assets needs a way to get one: the mission places one for the side,
//! or sells one to the player. A plane's ability needs an air entry.

use serde::{Deserialize, Serialize};

use crate::abilities::largest::vehicle;
use crate::content::{ApproachDef, Content};
use crate::core::clock::Duration;
use crate::core::ids::{AbilityDefId, StructureDefId, UnitDefId};
use crate::core::math::Scalar;
use crate::forces::{PerSide, Side};
use crate::map::Map;
use crate::mission::{CommandPointRules, SideAbilities};
use crate::setup::{DefenseStructure, FieldError};

/// At most this many abilities per side (hotkeys 1–9).
pub const MAX_ABILITIES: usize = 9;
const EVERY: (Scalar, Scalar) = (1.0, 600.0);
const MAX_POINTS: (u32, u32) = (1, 99);

/// Each side's abilities; a side left out has none, and no command points.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct AbilitiesDef {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defender: Option<SideAbilitiesDef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attacker: Option<SideAbilitiesDef>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SideAbilitiesDef {
    /// Ability ids, in the order the ability bar shows them.
    #[serde(rename = "use")]
    pub uses: Vec<String>,
    /// The side's income; none: it earns nothing (abilities cast from assets cost nothing).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command_points: Option<CommandPointsDef>,
    /// The map's air entries (by name) the side's planes fly from.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub air_entries: Vec<String>,
    /// The unit its paratroopers are (plan M22): soldiers on foot. Left out: the unit the
    /// ability drops.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paratroopers: Option<String>,
    /// Structures placed for the side before the first tick, for free, through the same
    /// checks as the defense's (but anywhere on the map): its guns, stations and posts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assets: Vec<DefenseStructure>,
}

/// A side's income of command points: `start` from the beginning, one more every `every`
/// seconds of the assault, up to `max`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CommandPointsDef {
    pub start: u32,
    pub every: Scalar,
    pub max: u32,
}

impl AbilitiesDef {
    pub fn of(&self, side: Side) -> Option<&SideAbilitiesDef> {
        match side {
            Side::Defender => self.defender.as_ref(),
            Side::Attacker => self.attacker.as_ref(),
        }
    }
}

/// The kinds of the structures the mission places for the side.
fn placed(
    def: &SideAbilitiesDef,
    path: &str,
    content: &Content,
) -> Result<Vec<StructureDefId>, FieldError> {
    def.assets
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let id = s.structure();
            content.structure_id(id).ok_or_else(|| {
                FieldError::new(
                    format!("{path}.assets[{i}]"),
                    format!("unknown structure \"{id}\""),
                )
            })
        })
        .collect()
}

/// The side's air entries, as indices into the map's, each once.
fn air_entries(
    def: &SideAbilitiesDef,
    path: &str,
    cx: &Context<'_>,
) -> Result<Vec<usize>, FieldError> {
    let mut out = Vec::new();
    for (i, name) in def.air_entries.iter().enumerate() {
        let field = format!("{path}.airEntries[{i}]");
        let entry = cx
            .map
            .air_entries
            .iter()
            .position(|e| e.name == *name)
            .ok_or_else(|| FieldError::new(&field, format!("no air entry named \"{name}\"")))?;
        if out.contains(&entry) {
            return Err(FieldError::new(
                field,
                format!("\"{name}\" is listed twice"),
            ));
        }
        out.push(entry);
    }
    Ok(out)
}

/// The unit the side's paratroopers are, if the mission names one: soldiers on foot.
fn paratroopers(
    def: &SideAbilitiesDef,
    path: &str,
    content: &Content,
) -> Result<Option<UnitDefId>, FieldError> {
    let Some(id) = &def.paratroopers else {
        return Ok(None);
    };
    let fail = |problem: String| FieldError::new(format!("{path}.paratroopers"), problem);
    let unit = content
        .unit_id(id)
        .ok_or_else(|| fail(format!("unknown unit \"{id}\"")))?;
    let u = content.unit(unit);
    if vehicle(u) || u.mobility.emplaced() {
        return Err(fail(format!(
            "{} can't jump: only soldiers on foot can",
            u.name
        )));
    }
    Ok(Some(unit))
}

/// What the abilities are checked against besides the content.
pub struct Context<'a> {
    pub map: &'a Map,
    pub player: Side,
    /// The structures the mission sells the player (none if the start didn't check out:
    /// then whether a side can get its assets isn't judged).
    pub sells: Option<&'a [StructureDefId]>,
}

/// Checks each side's abilities, income, air entries and assets against the content and
/// the map.
pub fn abilities(
    def: &AbilitiesDef,
    content: &Content,
    cx: &Context<'_>,
) -> Result<PerSide<SideAbilities>, FieldError> {
    Ok(PerSide {
        defender: side(def, Side::Defender, content, cx)?,
        attacker: side(def, Side::Attacker, content, cx)?,
    })
}

fn side(
    def: &AbilitiesDef,
    side: Side,
    content: &Content,
    cx: &Context<'_>,
) -> Result<SideAbilities, FieldError> {
    let Some(def) = def.of(side) else {
        return Ok(SideAbilities::default());
    };
    let path = format!("abilities.{}", side.name());
    let mut uses: Vec<AbilityDefId> = Vec::new();
    for (i, id) in def.uses.iter().enumerate() {
        let field = format!("{path}.use[{i}]");
        let ability = content
            .ability_id(id)
            .ok_or_else(|| FieldError::new(&field, format!("no ability \"{id}\"")))?;
        if uses.contains(&ability) {
            return Err(FieldError::new(field, format!("\"{id}\" is listed twice")));
        }
        if uses.len() == MAX_ABILITIES {
            return Err(FieldError::new(
                field,
                format!("at most {MAX_ABILITIES} abilities per side"),
            ));
        }
        uses.push(ability);
    }
    let placed = placed(def, &path, content)?;
    let air_entries = air_entries(def, &path, cx)?;
    let paratroopers = paratroopers(def, &path, content)?;
    for (i, &ability) in uses.iter().enumerate() {
        let field = format!("{path}.use[{i}]");
        let a = content.ability(ability);
        if let Some(assets) = &a.assets
            && let Some(sells) = cx.sells
        {
            let sold = side == cx.player && assets.structures.iter().any(|k| sells.contains(k));
            if !sold && !placed.iter().any(|&k| assets.of_kind(k)) {
                let names: Vec<&str> = assets
                    .structures
                    .iter()
                    .map(|&k| content.structure(k).id.as_str())
                    .collect();
                return Err(FieldError::new(
                    field,
                    format!(
                        "{} comes from {}: place one in assets or sell one in prep",
                        a.name,
                        names.join(" or ")
                    ),
                ));
            }
        }
        if matches!(a.approach, ApproachDef::AirEntry { .. }) && air_entries.is_empty() {
            return Err(FieldError::new(
                field,
                format!(
                    "{}'s plane needs an air entry: list one in airEntries",
                    a.name
                ),
            ));
        }
    }
    let Some(points) = def.command_points else {
        return Ok(SideAbilities {
            uses,
            points: CommandPointRules::default(),
            air_entries,
            paratroopers,
        });
    };
    let field = format!("{path}.commandPoints");
    let (lo, hi) = EVERY;
    if !(points.every.is_finite() && (lo..=hi).contains(&points.every)) {
        return Err(FieldError::new(
            field,
            format!("every must be between {lo} and {hi}, got {}", points.every),
        ));
    }
    let (lo, hi) = MAX_POINTS;
    if !(lo..=hi).contains(&points.max) {
        return Err(FieldError::new(
            field,
            format!("max must be between {lo} and {hi}, got {}", points.max),
        ));
    }
    if points.start > points.max {
        return Err(FieldError::new(
            field,
            format!("start ({}) is more than max ({})", points.start, points.max),
        ));
    }
    Ok(SideAbilities {
        uses,
        points: CommandPointRules {
            start: points.start,
            every: Duration(Duration::from_seconds(points.every).0.max(1)),
            max: points.max,
        },
        air_entries,
        paratroopers,
    })
}

#[cfg(test)]
mod tests;
