//! The mission's objective, score and briefing, as read and validated (plan M10,
//! Decisions 1 and 8). An objective is written from the defender's side; a mission without
//! one never ends on its own.

use serde::{Deserialize, Serialize};

use crate::core::clock::Duration;
use crate::core::ids::{DestructibleId, SectorId};
use crate::core::math::Scalar;
use crate::forces::{PerSide, Side};
use crate::map::{DestructibleKind, Map};
use crate::objectives::{Objective, ObjectiveKind, ScoreRules, ScoreWeights, TierThresholds};
use crate::setup::FieldError;

/// The shortest and longest objective clock, s.
const SECONDS: (Scalar, Scalar) = (60.0, 3600.0);
/// The heaviest score weight per unit.
const MAX_WEIGHT: u32 = 10_000;
const NAME_CHARS: usize = 40;
const TEXT_CHARS: usize = 400;

/// What the mission asks of the player.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum ObjectiveDef {
    /// Keep the `keep` sectors for `seconds` of the assault.
    HoldTheLine { keep: Vec<String>, seconds: Scalar },
    /// Blow every bridge of `bridges` within `seconds`, keeping the `keep` sectors.
    Demolish {
        bridges: Vec<String>,
        keep: Vec<String>,
        seconds: Scalar,
    },
}

/// The mission's name and a short text for the briefing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Briefing {
    pub name: String,
    pub text: String,
}

/// Points per unit of each term, and the tier thresholds (Bronze is any win).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ScoreDef {
    pub per: ScoreWeights,
    pub tiers: TierThresholds,
}

/// Checks the briefing's lengths.
pub fn briefing(b: &Briefing) -> Result<(), FieldError> {
    if b.name.trim().is_empty() {
        return Err(FieldError::new("briefing.name", "must not be empty"));
    }
    let name = b.name.chars().count();
    if name > NAME_CHARS {
        return Err(FieldError::new(
            "briefing.name",
            format!("is {name} characters, more than {NAME_CHARS}"),
        ));
    }
    let text = b.text.chars().count();
    if text > TEXT_CHARS {
        return Err(FieldError::new(
            "briefing.text",
            format!("is {text} characters, more than {TEXT_CHARS}"),
        ));
    }
    Ok(())
}

/// What the objective's checks read from the rest of the setup.
pub struct Context<'a> {
    pub player: Side,
    pub prep: bool,
    pub waves: usize,
    pub starting: &'a PerSide<Vec<SectorId>>,
    pub map: &'a Map,
}

/// Checks the objective and its score, and resolves the names.
pub fn objective(
    def: Option<&ObjectiveDef>,
    score: Option<&ScoreDef>,
    c: &Context<'_>,
) -> Result<Option<Objective>, FieldError> {
    let Some(def) = def else {
        return match score {
            Some(_) => Err(FieldError::new("score", "a score needs an objective")),
            None => Ok(None),
        };
    };
    if c.player != Side::Defender {
        return Err(FieldError::new(
            "objective",
            "an objective needs the player to defend",
        ));
    }
    if !c.prep {
        return Err(FieldError::new(
            "objective",
            "an objective needs a mission that starts in prep",
        ));
    }
    if c.waves == 0 {
        return Err(FieldError::new("objective", "an objective needs an attack"));
    }
    let (keep, seconds, kind) = match def {
        ObjectiveDef::HoldTheLine { keep, seconds } => (keep, *seconds, ObjectiveKind::HoldTheLine),
        ObjectiveDef::Demolish {
            bridges,
            keep,
            seconds,
        } => (
            keep,
            *seconds,
            ObjectiveKind::Demolish {
                bridges: targets(bridges, c.map)?,
            },
        ),
    };
    let keep = kept(keep, c)?;
    if !(seconds.is_finite() && (SECONDS.0..=SECONDS.1).contains(&seconds)) {
        return Err(FieldError::new(
            "objective.seconds",
            format!(
                "must be between {} and {}, got {seconds}",
                SECONDS.0, SECONDS.1
            ),
        ));
    }
    let score = score.ok_or_else(|| FieldError::new("score", "an objective needs a score"))?;
    Ok(Some(Objective {
        kind,
        keep,
        seconds: Duration::from_seconds(seconds),
        score: rules(score)?,
    }))
}

fn kept(names: &[String], c: &Context<'_>) -> Result<Vec<SectorId>, FieldError> {
    if names.is_empty() {
        return Err(FieldError::new(
            "objective.keep",
            "name at least one sector",
        ));
    }
    let mut out: Vec<SectorId> = Vec::with_capacity(names.len());
    for (i, name) in names.iter().enumerate() {
        let field = format!("objective.keep[{i}]");
        let Some((id, _)) = c.map.sectors.iter().find(|(_, s)| s.name == *name) else {
            return Err(FieldError::new(
                field,
                format!("no sector named \"{name}\""),
            ));
        };
        if !c.starting.defender.contains(&id) {
            return Err(FieldError::new(
                field,
                format!("\"{name}\" isn't the defender's at the start"),
            ));
        }
        if out.contains(&id) {
            return Err(FieldError::new(field, format!("\"{name}\" is named twice")));
        }
        out.push(id);
    }
    Ok(out)
}

fn targets(names: &[String], map: &Map) -> Result<Vec<DestructibleId>, FieldError> {
    if names.is_empty() {
        return Err(FieldError::new(
            "objective.bridges",
            "name at least one bridge",
        ));
    }
    let mut out: Vec<DestructibleId> = Vec::with_capacity(names.len());
    for (i, name) in names.iter().enumerate() {
        let field = format!("objective.bridges[{i}]");
        let id = map
            .destructible_named(name)
            .ok_or_else(|| FieldError::new(&field, format!("no bridge named \"{name}\"")))?;
        if !matches!(map.destructible(id).kind, DestructibleKind::Bridge) {
            return Err(FieldError::new(
                field,
                format!("\"{name}\" is a building, not a bridge"),
            ));
        }
        if out.contains(&id) {
            return Err(FieldError::new(field, format!("\"{name}\" is named twice")));
        }
        out.push(id);
    }
    Ok(out)
}

fn rules(def: &ScoreDef) -> Result<ScoreRules, FieldError> {
    let p = def.per;
    for (name, v) in [
        ("held", p.held),
        ("retaken", p.retaken),
        ("kept", p.kept),
        ("supplies", p.supplies),
        ("secondsLeft", p.seconds_left),
    ] {
        if v > MAX_WEIGHT {
            return Err(FieldError::new(
                format!("score.per.{name}"),
                format!("must be at most {MAX_WEIGHT}, got {v}"),
            ));
        }
    }
    let t = def.tiers;
    let steps = [
        ("silver", t.silver),
        ("gold", t.gold),
        ("platinum", t.platinum),
        ("diamond", t.diamond),
    ];
    for pair in steps.windows(2) {
        let ((low, a), (high, b)) = (pair[0], pair[1]);
        if b <= a {
            return Err(FieldError::new(
                "score.tiers",
                format!("{high} ({b}) must be more than {low} ({a})"),
            ));
        }
    }
    Ok(ScoreRules {
        per: def.per,
        tiers: def.tiers,
    })
}

#[cfg(test)]
mod tests;
