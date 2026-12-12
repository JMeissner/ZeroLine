//! The mission's command post and Supplies (plan M24), as read and validated.

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::core::grid::Cell;
use crate::core::ids::SectorId;
use crate::core::math::{Scalar, Vec2};
use crate::forces::{PerSide, Side};
use crate::map::Map;
use crate::mission::{CommandPost, SuppliesRules};
use crate::orders::{Layout, ground_site};
use crate::setup::{FieldError, MAX_BUDGET};

const BOUNTY: (Scalar, Scalar) = (0.0, 10.0);
const MAX_SQUADS: (u32, u32) = (1, 1000);

/// Where the player's command post stands. Losing it loses the mission, and the squads
/// bought during the assault come from it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CommandPostDef {
    /// Its middle, m: inside a sector the objective keeps.
    pub at: Vec2,
}

/// What a kill pays, how many squads a side may have, and what the attacker starts with. The
/// player starts with its prep budget.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SuppliesDef {
    /// The share of a killed soldier's cost (his unit's cost ÷ its squad size) it pays the
    /// other side (0, the default: nothing).
    #[serde(default)]
    pub bounty: Scalar,
    /// The most squads a side may have standing for it to buy another in the assault.
    #[serde(default = "max_squads")]
    pub max_squads: PerSide<u32>,
    #[serde(default)]
    pub attacker: StockDef,
}

/// What a side has at the start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct StockDef {
    pub start: u32,
}

fn max_squads() -> PerSide<u32> {
    PerSide {
        defender: 60,
        attacker: 120,
    }
}

impl Default for SuppliesDef {
    fn default() -> SuppliesDef {
        SuppliesDef {
            bounty: 0.0,
            max_squads: max_squads(),
            attacker: StockDef::default(),
        }
    }
}

/// Checks the rules for Supplies; `budget` is what `player` starts with.
pub fn supplies(def: &SuppliesDef, player: Side, budget: u32) -> Result<SuppliesRules, FieldError> {
    let (lo, hi) = BOUNTY;
    if !(def.bounty.is_finite() && (lo..=hi).contains(&def.bounty)) {
        return Err(FieldError::new(
            "supplies.bounty",
            format!("must be between {lo} and {hi}, got {}", def.bounty),
        ));
    }
    for side in Side::BOTH {
        let (most, (lo, hi)) = (def.max_squads.get(side), MAX_SQUADS);
        if !(lo..=hi).contains(&most) {
            return Err(FieldError::new(
                format!("supplies.maxSquads.{}", side.name()),
                format!("must be between {lo} and {hi}, got {most}"),
            ));
        }
    }
    if def.attacker.start > MAX_BUDGET {
        return Err(FieldError::new(
            "supplies.attacker.start",
            format!("must be at most {MAX_BUDGET}, got {}", def.attacker.start),
        ));
    }
    let mut start = PerSide {
        defender: 0,
        attacker: def.attacker.start,
    };
    *start.of_mut(player) = budget;
    Ok(SuppliesRules {
        start,
        bounty: def.bounty,
        max_squads: def.max_squads,
    })
}

/// What the command post is checked against.
pub struct Context<'a> {
    pub player: Side,
    /// The sectors it may stand in: those the objective keeps, or the player's.
    pub sectors: &'a [SectorId],
    pub home: &'a PerSide<Vec2>,
    pub content: &'a Content,
    pub map: &'a Map,
}

/// Checks where the command post stands: on ground it may stand on, with its middle in one
/// of `sectors`, clear of where squads run to.
pub fn command_post(def: CommandPostDef, c: &Context<'_>) -> Result<CommandPost, FieldError> {
    let fail = |p: String| FieldError::new("commandPost.at", p);
    let (id, kind) = c
        .content
        .structures()
        .find(|(_, s)| s.command_post())
        .ok_or_else(|| fail("the content has no command post".into()))?;
    if c.map.cell_at(def.at).is_none() {
        return Err(fail(format!(
            "({}, {}) is outside the map",
            def.at.x, def.at.y
        )));
    }
    let sector = c.map.sectors.sector_at(def.at);
    if !c.sectors.contains(&sector) {
        let names: Vec<&str> = c
            .sectors
            .iter()
            .map(|&s| c.map.sectors.get(s).name.as_str())
            .collect();
        return Err(fail(format!(
            "stands in \"{}\", which the player can lose: put it in {}",
            c.map.sectors.get(sector).name,
            names.join(" or ")
        )));
    }
    let layout = Layout::Piece {
        at: corner(def.at, kind.size(false), c.map.cell_size()),
        turned: false,
    };
    let footprint = ground_site(kind, layout, c.map).map_err(fail)?;
    let covers = |p: Vec2| {
        c.map
            .cell_at(p)
            .is_some_and(|cell| footprint.contains(cell))
    };
    if covers(c.home.get(c.player)) {
        return Err(fail("covers the player's home".into()));
    }
    if let Some((_, s)) = c
        .map
        .sectors
        .iter()
        .find(|&(id, _)| covers(c.map.rally_point(id)))
    {
        return Err(fail(format!("covers {}'s rally point", s.name)));
    }
    Ok(CommandPost {
        def: id,
        side: c.player,
        footprint,
    })
}

/// The top-left cell of a piece of `size` cells with its middle nearest `at`.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)] // map sides are at most 1,536 cells, and it's at least 0
fn corner(at: Vec2, (width, height): (u32, u32), cell_size: Scalar) -> Cell {
    let first = |p: Scalar, size: u32| (p / cell_size - size as Scalar / 2.0).round().max(0.0);
    Cell {
        x: first(at.x, width) as u32,
        y: first(at.y, height) as u32,
    }
}

#[cfg(test)]
mod tests;
