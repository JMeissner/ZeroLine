//! The attack: waves of the attacker's squads, each group arriving at a map entry (or at a
//! forward sector, `mission::reinforce`), and the doctrine that commands them. Checked here,
//! spawned by `reinforce`.
//!
//! The mission says what attacks and when; the doctrine says where and how (plan M8,
//! Decision 1). With a doctrine, groups take no order: they arrive holding and the commander
//! takes them. Without one (the debug missions), each group needs `moveTo` or `assault`,
//! and nothing commands it afterwards.

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::core::clock::Duration;
use crate::core::math::Scalar;
use crate::core::rng::Rng;
use crate::forces::{Forces, Side, SquadOrder};
use crate::map::Map;
use crate::mission::{CommanderKind, Group, Wave, WaveGroup};
use crate::setup::{FieldError, MAX_AGENTS};

/// The most waves an attack may have.
pub const MAX_WAVES: usize = 1000;
/// The wave interval's range, s.
const INTERVAL: (Scalar, Scalar) = (10.0, 1200.0);

/// The attacker's waves, and who commands them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Attack {
    /// A doctrine `id` from `doctrines.json`. Without one, the waves are scripted: each
    /// group carries its own order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doctrine: Option<String>,
    /// Seconds between waves at momentum 0.
    pub interval: Scalar,
    /// The first arrives when the assault starts; each next one when the wave clock is due.
    pub waves: Vec<WaveDef>,
}

impl Default for Attack {
    /// No waves (the debug battles).
    fn default() -> Attack {
        Attack {
            doctrine: None,
            interval: 60.0,
            waves: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct WaveDef {
    pub groups: Vec<WaveGroupDef>,
}

/// `count` squads of one unit, arriving at the entry `from` (or a forward sector). Without a
/// doctrine, all with the same order: `moveTo` or `assault`; with one, no order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct WaveGroupDef {
    /// A unit `id` from `units.json`.
    pub unit: String,
    pub count: u32,
    /// A map entry's name.
    pub from: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<SquadOrder>,
}

/// The checked attack.
pub struct Checked {
    pub waves: Vec<Wave>,
    pub interval: Duration,
    pub commander: CommanderKind,
}

/// Checks the attack and resolves it. `placed` is the agents the setup places itself; with
/// every wave they must stay under `MAX_AGENTS`. Each wave must fit at its entries (checked
/// by spawning it on scratch forces).
pub fn waves(
    attack: &Attack,
    placed: u64,
    content: &Content,
    map: &Map,
) -> Result<Checked, FieldError> {
    let commander =
        match &attack.doctrine {
            None => CommanderKind::Scripted,
            Some(id) => CommanderKind::Doctrine(content.doctrine_id(id).ok_or_else(|| {
                FieldError::new("attack.doctrine", format!("no doctrine \"{id}\""))
            })?),
        };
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
            let order = group_order(commander, group.order, map, &field)?;
            total += u64::from(group.count) * u64::from(content.unit(unit).squad_size);
            groups.push(WaveGroup {
                unit,
                count: group.count,
                entry,
                order,
            });
        }
        let at_entries: Vec<Group> = groups
            .iter()
            .map(|g| {
                let faces = g.order.to().unwrap_or(map.bounds().center());
                g.at(map.entries[g.entry].at, faces)
            })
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
    Ok(Checked {
        waves,
        interval: Duration::from_seconds(attack.interval),
        commander,
    })
}

/// A group's order: none with a doctrine (it holds until the commander takes it), else
/// `moveTo` or `assault` to a point on the map.
fn group_order(
    commander: CommanderKind,
    order: Option<SquadOrder>,
    map: &Map,
    field: &dyn Fn(&str) -> String,
) -> Result<SquadOrder, FieldError> {
    match (commander, order) {
        (CommanderKind::Doctrine(_), Some(_)) => Err(FieldError::new(
            field("order"),
            "the doctrine gives the orders",
        )),
        (CommanderKind::Doctrine(_), None) => Ok(SquadOrder::Hold),
        (CommanderKind::Scripted, order) => {
            let Some(to) = order.and_then(SquadOrder::to) else {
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
            Ok(order.unwrap_or_default())
        }
    }
}

/// The side every wave is on.
pub const WAVE_SIDE: Side = Side::Attacker;
