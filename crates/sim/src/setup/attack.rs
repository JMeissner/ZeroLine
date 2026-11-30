//! The attack: scripted waves of the attacker's squads, each group arriving at a map entry
//! (or at a forward sector, `mission::reinforce`). Checked here, spawned by `reinforce`.

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::core::clock::Duration;
use crate::core::math::Scalar;
use crate::core::rng::Rng;
use crate::forces::{Forces, Side, SquadOrder};
use crate::map::Map;
use crate::mission::{Group, Wave, WaveGroup};
use crate::setup::{FieldError, MAX_AGENTS};

/// The most waves an attack may have.
pub const MAX_WAVES: usize = 1000;
/// The wave interval's range, s.
const INTERVAL: (Scalar, Scalar) = (10.0, 1200.0);

/// The attacker's waves (M8's doctrine replaces the scripted list; the clock stays).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Attack {
    /// Seconds between waves at momentum 0.
    pub interval: Scalar,
    /// The first arrives when the assault starts; each next one when the wave clock is due.
    pub waves: Vec<WaveDef>,
}

impl Default for Attack {
    /// No waves (the debug battles).
    fn default() -> Attack {
        Attack {
            interval: 60.0,
            waves: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct WaveDef {
    pub groups: Vec<WaveGroupDef>,
}

/// `count` squads of one unit, arriving at the entry `from` (or a forward sector), all with
/// the same order: `moveTo` or `assault`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct WaveGroupDef {
    /// A unit `id` from `units.json`.
    pub unit: String,
    pub count: u32,
    /// A map entry's name.
    pub from: String,
    pub order: SquadOrder,
}

/// Checks the attack and resolves it. `placed` is the agents the setup places itself; with
/// every wave they must stay under `MAX_AGENTS`. Each wave must fit at its entries (checked
/// by spawning it on scratch forces).
pub fn waves(
    attack: &Attack,
    placed: u64,
    content: &Content,
    map: &Map,
) -> Result<(Vec<Wave>, Duration), FieldError> {
    let (lo, hi) = INTERVAL;
    if !(attack.interval.is_finite() && (lo..=hi).contains(&attack.interval)) {
        return Err(FieldError::new(
            "attack.interval",
            format!("must be between {lo} and {hi}, got {}", attack.interval),
        ));
    }
    if attack.waves.len() > MAX_WAVES {
        return Err(FieldError::new(
            "attack.waves",
            format!("at most {MAX_WAVES} waves, got {}", attack.waves.len()),
        ));
    }
    let mut total = placed;
    let mut waves = Vec::with_capacity(attack.waves.len());
    for (w, wave) in attack.waves.iter().enumerate() {
        let mut groups = Vec::with_capacity(wave.groups.len());
        for (g, group) in wave.groups.iter().enumerate() {
            let field = |name: &str| format!("attack.waves[{w}].groups[{g}].{name}");
            let unit = content.unit_id(&group.unit).ok_or_else(|| {
                FieldError::new(field("unit"), format!("unknown unit \"{}\"", group.unit))
            })?;
            if group.count == 0 {
                return Err(FieldError::new(field("count"), "must be at least 1"));
            }
            let Some(entry) = map.entries.iter().position(|e| e.name == group.from) else {
                return Err(FieldError::new(
                    field("from"),
                    format!("no entry named \"{}\"", group.from),
                ));
            };
            let at = map.entries[entry].at;
            let class = content.class_of(unit);
            if let Some(kind) = map.ground_kind_at(at)
                && !class.passable(kind)
            {
                return Err(FieldError::new(
                    field("from"),
                    format!("{} can't stand on {}", class.name, kind.name()),
                ));
            }
            let Some(to) = group.order.to() else {
                return Err(FieldError::new(
                    field("order"),
                    "a wave needs moveTo or assault",
                ));
            };
            if map.ground_kind_at(to).is_none() {
                return Err(FieldError::new(
                    field("order.to"),
                    format!("({}, {}) is outside the map", to.x, to.y),
                ));
            }
            total += u64::from(group.count) * u64::from(content.unit(unit).squad_size);
            groups.push(WaveGroup {
                unit,
                count: group.count,
                entry,
                order: group.order,
            });
        }
        let at_entries: Vec<Group> = groups
            .iter()
            .map(|g| g.at(map.entries[g.entry].at))
            .collect();
        crate::forces::spawn_groups(
            &at_entries,
            &format!("attack.waves[{w}].groups"),
            content,
            map,
            &mut Rng::new(0, 0),
            &mut Forces::default(),
        )?;
        waves.push(Wave { groups });
    }
    if total > u64::from(MAX_AGENTS) {
        return Err(FieldError::new(
            "attack",
            format!(
                "{total} agents with the placed squads is more than the maximum of {MAX_AGENTS}"
            ),
        ));
    }
    Ok((waves, Duration::from_seconds(attack.interval)))
}

/// The side every wave is on.
pub const WAVE_SIDE: Side = Side::Attacker;
