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
use crate::core::ids::FrontId;
use crate::core::math::Scalar;
use crate::core::rng::Rng;
use crate::forces::{Forces, Side, SquadOrder};
use crate::map::Map;
use crate::mission::{CommanderKind, FrontRule, Group, Wave, WaveGroup};
use crate::setup::doctrines::{self, PhaseDef};
use crate::setup::generate::{self, GenerateDef};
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
    /// A doctrine `id` from `doctrines.json`, for the whole battle. Without one (and without
    /// `phases`), the waves are scripted: each group carries its own order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doctrine: Option<String>,
    /// Instead of `doctrine`: the commander's doctrines in order, each until its condition
    /// holds; a phase naming several is a pool it picks from by situation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub phases: Vec<PhaseDef>,
    /// Seconds between waves at momentum 0.
    pub interval: Scalar,
    /// Fronts after the main one, each with its own entries, held back until it opens.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fronts: Vec<FrontDef>,
    /// The first arrives when the assault starts; each next one when the wave clock is due.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waves: Vec<WaveDef>,
    /// Instead of `waves` (with a doctrine): the waves drawn from a mix, each a little
    /// stronger than the last (the groundwork for endless mode).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generate: Option<GenerateDef>,
}

/// A front of the attack after the main one: wave groups from its `entries` are held until
/// it opens, then arrive together; from then on its waves come in as the others do. A
/// doctrine commands its squads as their own effort (*Recon in force* probes and strikes
/// with them separately).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FrontDef {
    /// Map entry names, each in at most one front.
    pub entries: Vec<String>,
    pub opens: OpensDef,
}

/// When a front opens.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum OpensDef {
    /// When the attacker takes the sector named `sector`.
    Taken { sector: String },
}

impl Default for Attack {
    /// No waves (the debug battles).
    fn default() -> Attack {
        Attack {
            doctrine: None,
            phases: Vec::new(),
            interval: 60.0,
            fronts: Vec::new(),
            waves: Vec::new(),
            generate: None,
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
    /// With a doctrine: other entries of the same front the commander may send it to
    /// instead (it picks one for the whole wave a little before it arrives).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub or: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<SquadOrder>,
}

/// The checked attack.
pub struct Checked {
    pub waves: Vec<Wave>,
    pub interval: Duration,
    pub fronts: Vec<FrontRule>,
    pub commander: CommanderKind,
}

/// The attack's waves: listed, or generated (which needs a doctrine).
fn wave_defs<'a>(
    attack: &'a Attack,
    commander: &CommanderKind,
    content: &Content,
) -> Result<std::borrow::Cow<'a, [WaveDef]>, FieldError> {
    match &attack.generate {
        None => Ok(std::borrow::Cow::Borrowed(&attack.waves)),
        Some(_) if !attack.waves.is_empty() => Err(FieldError::new(
            "attack.generate",
            "give waves or generate them, not both",
        )),
        Some(_) if matches!(commander, CommanderKind::Scripted) => Err(FieldError::new(
            "attack.generate",
            "generated waves need a doctrine to command them",
        )),
        Some(def) => Ok(std::borrow::Cow::Owned(generate::expand(def, content)?)),
    }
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
    let commander = doctrines::commander(attack, content, map)?;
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
    let defs = wave_defs(attack, &commander, content)?;
    let (fronts, front_of) = fronts(&attack.fronts, map)?;
    let mut total = placed;
    let mut waves = Vec::with_capacity(defs.len());
    for (w, wave) in defs.iter().enumerate() {
        let mut groups = Vec::with_capacity(wave.groups.len());
        for (g, group) in wave.groups.iter().enumerate() {
            let field = |name: &str| format!("attack.waves[{w}].groups[{g}].{name}");
            let unit = content.unit_id(&group.unit).ok_or_else(|| {
                FieldError::new(field("unit"), format!("unknown unit \"{}\"", group.unit))
            })?;
            if group.count == 0 {
                return Err(FieldError::new(field("count"), "must be at least 1"));
            }
            if content.unit(unit).mobility.emplaced() {
                return Err(FieldError::new(
                    field("unit"),
                    format!("{} never moves: it can't attack", content.unit(unit).name),
                ));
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
            let order = group_order(&commander, group.order, map, &field)?;
            let entries = routes(
                group, entry, &commander, &front_of, map, content, unit, &field,
            )?;
            total += u64::from(group.count) * u64::from(content.unit(unit).squad_size);
            groups.push(WaveGroup {
                unit,
                count: group.count,
                entry,
                entries,
                order,
                front: front_of[entry],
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
        fronts,
        commander,
    })
}

/// The fronts, and each map entry's front (the main one for entries no front names).
fn fronts(defs: &[FrontDef], map: &Map) -> Result<(Vec<FrontRule>, Vec<FrontId>), FieldError> {
    if defs.len() >= usize::from(u8::MAX) {
        return Err(FieldError::new("attack.fronts", "too many fronts"));
    }
    let mut front_of = vec![FrontId::MAIN; map.entries.len()];
    let mut rules = Vec::with_capacity(defs.len());
    for (i, f) in defs.iter().enumerate() {
        let id = FrontId(u8::try_from(i + 1).expect("checked above"));
        if f.entries.is_empty() {
            return Err(FieldError::new(
                format!("attack.fronts[{i}].entries"),
                "a front needs an entry",
            ));
        }
        for (k, name) in f.entries.iter().enumerate() {
            let field = format!("attack.fronts[{i}].entries[{k}]");
            let Some(e) = map.entries.iter().position(|e| e.name == *name) else {
                return Err(FieldError::new(field, format!("no entry named \"{name}\"")));
            };
            if front_of[e] != FrontId::MAIN {
                return Err(FieldError::new(
                    field,
                    format!("\"{name}\" is in another front already"),
                ));
            }
            front_of[e] = id;
        }
        let OpensDef::Taken { sector } = &f.opens;
        let Some((opens, _)) = map.sectors.iter().find(|(_, s)| s.name == *sector) else {
            return Err(FieldError::new(
                format!("attack.fronts[{i}].opens.sector"),
                format!("no sector named \"{sector}\""),
            ));
        };
        rules.push(FrontRule { opens });
    }
    Ok((rules, front_of))
}

/// The entries a group may arrive at, as a bit set of entry indices: its own, and with a
/// doctrine, those in `or` (of its own front, ground its class can stand on).
#[allow(clippy::too_many_arguments)]
fn routes(
    group: &WaveGroupDef,
    entry: usize,
    commander: &CommanderKind,
    front_of: &[FrontId],
    map: &Map,
    content: &Content,
    unit: crate::core::ids::UnitDefId,
    field: &dyn Fn(&str) -> String,
) -> Result<u64, FieldError> {
    let bit = |e: usize| {
        (e < 64).then(|| 1u64 << e).ok_or_else(|| {
            FieldError::new(
                field("or"),
                "only the first 64 entries can be chosen between",
            )
        })
    };
    if group.or.is_empty() {
        return Ok(if entry < 64 { 1 << entry } else { 0 });
    }
    if matches!(commander, CommanderKind::Scripted) {
        return Err(FieldError::new(
            field("or"),
            "only a doctrine sends a wave elsewhere",
        ));
    }
    let mut set = bit(entry)?;
    let class = content.class_of(unit);
    for name in &group.or {
        let Some(e) = map.entries.iter().position(|x| x.name == *name) else {
            return Err(FieldError::new(
                field("or"),
                format!("no entry named \"{name}\""),
            ));
        };
        if front_of[e] != front_of[entry] {
            return Err(FieldError::new(
                field("or"),
                format!("\"{name}\" is on another front than \"{}\"", group.from),
            ));
        }
        if let Some(kind) = map.ground_kind_at(map.entries[e].at)
            && !class.passable(kind)
        {
            return Err(FieldError::new(
                field("or"),
                format!(
                    "{} can't stand on {} at \"{name}\"",
                    class.name,
                    kind.name()
                ),
            ));
        }
        set |= bit(e)?;
    }
    Ok(set)
}

/// A group's order: none with a doctrine (it holds until the commander takes it), else
/// `moveTo` or `assault` to a point on the map.
fn group_order(
    commander: &CommanderKind,
    order: Option<SquadOrder>,
    map: &Map,
    field: &dyn Fn(&str) -> String,
) -> Result<SquadOrder, FieldError> {
    match (commander, order) {
        (CommanderKind::Commanded(_), Some(_)) => Err(FieldError::new(
            field("order"),
            "the doctrine gives the orders",
        )),
        (CommanderKind::Commanded(_), None) => Ok(SquadOrder::Hold),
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
