//! Who commands the attack (plan M17): `attack.doctrine` (one doctrine for the whole
//! battle) or `attack.phases` (doctrines in order, each until its condition holds; a phase
//! with several is a pool the commander picks from by situation). Neither: the waves are
//! scripted.

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::core::clock::Duration;
use crate::core::math::Scalar;
use crate::map::Map;
use crate::mission::{CommanderKind, DoctrinePhase, Until};
use crate::setup::FieldError;
use crate::setup::attack::Attack;

/// The most phases a plan may have.
const MAX_PHASES: usize = 16;
/// A pool's stint, pushes.
const STINT: (u32, u32) = (1, 20);
/// `until.seconds`' range.
const SECONDS: (Scalar, Scalar) = (1.0, 7200.0);
/// `until.count`'s range (setbacks).
const SETBACKS: (u32, u32) = (1, 50);

/// One phase of the commander's plan.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PhaseDef {
    /// Doctrine `id`s from `doctrines.json`: one, or a pool the commander picks from by
    /// situation at each new push.
    pub doctrines: Vec<String>,
    /// In a pool: how many of a doctrine's pushes end before it picks again (1 by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stint: Option<u32>,
    /// When the phase ends; the last phase has none (it lasts to the end).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<UntilDef>,
}

/// When a phase ends.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum UntilDef {
    /// When `wave` waves have arrived.
    Wave { wave: u32 },
    /// `seconds` into the assault.
    Time { seconds: Scalar },
    /// When the attacker takes the sector named `sector`.
    Taken { sector: String },
    /// When `count` of the commander's pushes were spent.
    Setbacks { count: u32 },
}

/// The commander the attack names, checked.
pub fn commander(
    attack: &Attack,
    content: &Content,
    map: &Map,
) -> Result<CommanderKind, FieldError> {
    match (&attack.doctrine, attack.phases.is_empty()) {
        (None, true) => Ok(CommanderKind::Scripted),
        (Some(id), true) => {
            let d = content.doctrine_id(id).ok_or_else(|| {
                FieldError::new("attack.doctrine", format!("no doctrine \"{id}\""))
            })?;
            Ok(CommanderKind::doctrine(d))
        }
        (Some(_), false) => Err(FieldError::new(
            "attack.phases",
            "give a doctrine or phases, not both",
        )),
        (None, false) => phases(attack, content, map).map(CommanderKind::Commanded),
    }
}

fn phases(attack: &Attack, content: &Content, map: &Map) -> Result<Vec<DoctrinePhase>, FieldError> {
    if attack.phases.len() > MAX_PHASES {
        return Err(FieldError::new(
            "attack.phases",
            format!("at most {MAX_PHASES} phases, got {}", attack.phases.len()),
        ));
    }
    let last = attack.phases.len() - 1;
    let mut out = Vec::with_capacity(attack.phases.len());
    for (i, p) in attack.phases.iter().enumerate() {
        let field = |name: &str| format!("attack.phases[{i}].{name}");
        if p.doctrines.is_empty() {
            return Err(FieldError::new(field("doctrines"), "name at least one"));
        }
        let mut doctrines = Vec::with_capacity(p.doctrines.len());
        for id in &p.doctrines {
            let d = content.doctrine_id(id).ok_or_else(|| {
                FieldError::new(field("doctrines"), format!("no doctrine \"{id}\""))
            })?;
            if doctrines.contains(&d) {
                return Err(FieldError::new(
                    field("doctrines"),
                    format!("\"{id}\" is named twice"),
                ));
            }
            doctrines.push(d);
        }
        let stint = p.stint.unwrap_or(1);
        if !(STINT.0..=STINT.1).contains(&stint) {
            return Err(FieldError::new(
                field("stint"),
                format!("must be between {} and {}, got {stint}", STINT.0, STINT.1),
            ));
        }
        let until = match (&p.until, i == last) {
            (None, true) => Until::End,
            (Some(_), true) => {
                return Err(FieldError::new(
                    field("until"),
                    "the last phase lasts to the end: no until",
                ));
            }
            (None, false) => {
                return Err(FieldError::new(
                    field("until"),
                    "every phase but the last needs one",
                ));
            }
            (Some(u), false) => until(u, attack, map, &field)?,
        };
        out.push(DoctrinePhase {
            doctrines,
            stint,
            until,
        });
    }
    Ok(out)
}

fn until(
    until: &UntilDef,
    attack: &Attack,
    map: &Map,
    field: &dyn Fn(&str) -> String,
) -> Result<Until, FieldError> {
    match until {
        UntilDef::Wave { wave } => {
            let waves = attack
                .generate
                .as_ref()
                .map_or(attack.waves.len(), |g| g.waves as usize);
            match u16::try_from(*wave) {
                Ok(n) if n >= 1 && usize::from(n) <= waves => Ok(Until::Wave(n)),
                _ => Err(FieldError::new(
                    field("until.wave"),
                    format!("must be between 1 and {waves} (the waves), got {wave}"),
                )),
            }
        }
        UntilDef::Time { seconds } => {
            let (lo, hi) = SECONDS;
            if seconds.is_finite() && (lo..=hi).contains(seconds) {
                Ok(Until::Time(Duration::from_seconds(*seconds)))
            } else {
                Err(FieldError::new(
                    field("until.seconds"),
                    format!("must be between {lo} and {hi}, got {seconds}"),
                ))
            }
        }
        UntilDef::Taken { sector } => map
            .sectors
            .iter()
            .find(|(_, s)| s.name == *sector)
            .map(|(id, _)| Until::Taken(id))
            .ok_or_else(|| {
                FieldError::new(
                    field("until.sector"),
                    format!("no sector named \"{sector}\""),
                )
            }),
        UntilDef::Setbacks { count } => {
            let (lo, hi) = SETBACKS;
            if (lo..=hi).contains(count) {
                Ok(Until::Setbacks(*count))
            } else {
                Err(FieldError::new(
                    field("until.count"),
                    format!("must be between {lo} and {hi}, got {count}"),
                ))
            }
        }
    }
}
