//! The mission's abilities (plan M9, Decision 1): what each side may call in during the
//! assault, and how fast it earns the command points to pay for it.

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::core::clock::Duration;
use crate::core::ids::AbilityDefId;
use crate::core::math::Scalar;
use crate::forces::{PerSide, Side};
use crate::mission::{CommandPointRules, SideAbilities};
use crate::setup::FieldError;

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
    pub command_points: CommandPointsDef,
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

/// Checks each side's abilities and income against the content.
pub fn abilities(
    def: &AbilitiesDef,
    content: &Content,
) -> Result<PerSide<SideAbilities>, FieldError> {
    Ok(PerSide {
        defender: side(def, Side::Defender, content)?,
        attacker: side(def, Side::Attacker, content)?,
    })
}

fn side(def: &AbilitiesDef, side: Side, content: &Content) -> Result<SideAbilities, FieldError> {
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
    let points = def.command_points;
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
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::shipped_content;

    fn side(uses: &[&str], start: u32, every: Scalar, max: u32) -> SideAbilitiesDef {
        SideAbilitiesDef {
            uses: uses.iter().map(|s| (*s).to_owned()).collect(),
            command_points: CommandPointsDef { start, every, max },
        }
    }

    fn error(def: &AbilitiesDef) -> String {
        let e = abilities(def, &shipped_content()).unwrap_err();
        format!("setup.{}: {}", e.field, e.problem)
    }

    #[test]
    fn each_problem_names_its_field() {
        let defender = |s| AbilitiesDef {
            defender: Some(s),
            attacker: None,
        };
        assert_eq!(
            error(&defender(side(
                &["artillery_barrage", "recon_drone", "air_strik"],
                3,
                15.0,
                10
            ))),
            "setup.abilities.defender.use[2]: no ability \"air_strik\""
        );
        assert_eq!(
            error(&defender(side(
                &[
                    "recon_drone",
                    "artillery_barrage",
                    "air_strike",
                    "recon_drone"
                ],
                3,
                15.0,
                10
            ))),
            "setup.abilities.defender.use[3]: \"recon_drone\" is listed twice"
        );
        assert_eq!(
            error(&AbilitiesDef {
                defender: None,
                attacker: Some(side(&["artillery_barrage"], 8, 20.0, 6)),
            }),
            "setup.abilities.attacker.commandPoints: start (8) is more than max (6)"
        );
        assert_eq!(
            error(&defender(side(&[], 0, 0.5, 6))),
            "setup.abilities.defender.commandPoints: every must be between 1 and 600, got 0.5"
        );
        assert_eq!(
            error(&defender(side(&[], 0, 10.0, 100))),
            "setup.abilities.defender.commandPoints: max must be between 1 and 99, got 100"
        );
    }

    #[test]
    fn at_most_nine_abilities_per_side() {
        let mut def = shipped_content_def_with(10);
        let content = crate::content::Content::load(&def.0).unwrap();
        let ids: Vec<&str> = def.1.iter().map(String::as_str).collect();
        let e = abilities(
            &AbilitiesDef {
                defender: Some(side(&ids, 0, 10.0, 5)),
                attacker: None,
            },
            &content,
        )
        .unwrap_err();
        assert_eq!(e.field, "abilities.defender.use[9]");
        def.1.truncate(9);
        let ids: Vec<&str> = def.1.iter().map(String::as_str).collect();
        let ok = abilities(
            &AbilitiesDef {
                defender: Some(side(&ids, 0, 10.0, 5)),
                attacker: None,
            },
            &content,
        )
        .unwrap();
        assert_eq!(ok.defender.uses.len(), 9);
    }

    /// The shipped content with `n` copies of the barrage (`b0`, `b1`, …), and their ids.
    fn shipped_content_def_with(n: usize) -> (crate::content::ContentDef, Vec<String>) {
        let mut def = crate::testing::shipped_content_def();
        let barrage = def.abilities[0].clone();
        let ids: Vec<String> = (0..n).map(|i| format!("b{i}")).collect();
        for id in &ids {
            def.abilities.push(crate::content::AbilityDef {
                id: id.clone(),
                ..barrage.clone()
            });
        }
        (def, ids)
    }

    #[test]
    fn a_mission_without_the_block_has_no_abilities_and_no_points() {
        let none = abilities(&AbilitiesDef::default(), &shipped_content()).unwrap();
        for s in Side::BOTH {
            assert_eq!(*none.of(s), SideAbilities::default());
        }
        let json: AbilitiesDef = serde_json::from_str(
            r#"{ "defender": { "use": ["recon_drone"], "commandPoints": { "start": 1, "every": 15, "max": 10 } } }"#,
        )
        .unwrap();
        let some = abilities(&json, &shipped_content()).unwrap();
        assert_eq!(some.defender.points.every, Duration(300));
        assert_eq!(some.attacker, SideAbilities::default());
    }
}
