//! `MissionSetup`: what a simulation starts from, besides content, map and seed. It names
//! the player's side, each side's home (where its shaken squads go when it holds no safe
//! sector), who holds which sector at the start, the attack's waves and its doctrine, each
//! side's abilities and command points; and it starts
//! either straight in the assault (both sides placed: the debug and test battles,
//! `content/debug/*.json`) or in prep (a budget, a deployment area and what's for sale:
//! `content/missions/*.json`). `validate` turns it into the `Mission` the world keeps.

mod abilities;
mod attack;
mod defense;
mod doctrines;
mod generate;
mod objective;
mod starter;
mod territory;

pub use abilities::{AbilitiesDef, CommandPointsDef, MAX_ABILITIES, SideAbilitiesDef};
pub use attack::{Attack, FrontDef, MAX_WAVES, OpensDef, WAVE_SIDE, WaveDef, WaveGroupDef};
pub use defense::{
    Defense, DefenseLine, DefensePiece, DefensePlace, DefenseSquad, DefenseStructure, DefenseZone,
};
pub use doctrines::{PhaseDef, UntilDef};
pub use generate::{GenerateDef, MixDef, expand as generated_waves};
pub use objective::{Briefing, ObjectiveDef, ScoreDef};
pub use starter::{StarterGroup, StarterTemplate, starter};

use crate::mission::CommanderKind;

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::content::{Content, ContentProblem};
use crate::core::clock::Duration;
use crate::core::grid::Grid;
use crate::core::ids::{FrontId, SectorId, StructureDefId, UnitDefId};
use crate::core::math::Vec2;
use crate::forces::{PerSide, Side, SquadOrder};
use crate::map::{Map, MapProblem};
use crate::mission::{Group, Mission, Phase};

/// The most agents a setup may ask for (the slice targets 3,000; the engine aims for 10,000).
pub const MAX_AGENTS: u32 = 20_000;
/// The largest prep budget.
pub const MAX_BUDGET: u32 = 1_000_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct MissionSetup {
    /// The side `PlayerId(0)` commands.
    pub player: Side,
    /// Each side's rear, m: where its shaken squads go when it holds no sector that's safe.
    /// On ground every movement class can enter.
    pub home: PerSide<Vec2>,
    /// Sector names: who holds what at the start (each side's starting sectors). Every
    /// sector is named exactly once.
    pub territory: PerSide<Vec<String>>,
    /// The attacker's waves; none by default.
    #[serde(default)]
    pub attack: Attack,
    /// What each side may call in during the assault; none by default.
    #[serde(default)]
    pub abilities: AbilitiesDef,
    /// The mission's name and text, for the briefing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub briefing: Option<Briefing>,
    /// What wins and loses the battle; none by default (the battle never ends).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objective: Option<ObjectiveDef>,
    /// How a win is scored; required with an objective.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<ScoreDef>,
    pub start: Start,
}

/// How the mission starts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Start {
    /// Debug and test battles: both sides placed, the assault running from tick 0.
    Assault { squads: Vec<SquadGroup> },
    /// A mission: the player buys a defense, then starts the assault.
    Prep(Prep),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Prep {
    pub budget: u32,
    /// Sector names: where the player may deploy and build.
    pub deploy: Vec<String>,
    /// Unit ids for sale.
    pub units: Vec<String>,
    /// Structure ids for sale.
    pub structures: Vec<String>,
    /// The most of a structure for sale the player may have at once, by id (`{
    /// "artillery_gun": 4 }`); one not named is limited only by the budget.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "ts", tsify(optional, type = "Record<string, number>"))]
    pub limits: BTreeMap<String, u32>,
    /// What's placed before the first tick, paid from the budget; nothing by default.
    #[serde(default, skip_serializing_if = "Defense::is_empty")]
    pub defense: Defense,
}

/// `count` squads of one unit, spawned around `at`, all with the same order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SquadGroup {
    /// A unit `id` from `units.json`.
    pub unit: String,
    pub side: Side,
    /// Where the group is centered, m.
    pub at: Vec2,
    pub count: u32,
    #[serde(default)]
    pub order: SquadOrder,
}

/// Why a simulation couldn't start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SetupError {
    Content(Vec<ContentProblem>),
    Map(Vec<MapProblem>),
    Setup(FieldError),
}

/// A setup value that's wrong, and what's wrong with it. `field` is a path such as
/// `start.squads[2].unit`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldError {
    pub field: String,
    pub problem: String,
}

impl FieldError {
    pub fn new(field: impl Into<String>, problem: impl Into<String>) -> FieldError {
        FieldError {
            field: field.into(),
            problem: problem.into(),
        }
    }
}

impl fmt::Display for SetupError {
    /// One problem per line, so the message is readable as it is.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SetupError::Setup(e) => write!(f, "setup.{}: {}", e.field, e.problem),
            SetupError::Map(problems) => lines(f, problems),
            SetupError::Content(problems) => lines(f, problems),
        }
    }
}

fn lines<T: fmt::Display>(f: &mut fmt::Formatter<'_>, items: &[T]) -> fmt::Result {
    for (i, p) in items.iter().enumerate() {
        if i > 0 {
            writeln!(f)?;
        }
        write!(f, "{p}")?;
    }
    Ok(())
}

impl std::error::Error for SetupError {}

impl MissionSetup {
    /// A battle with both sides placed and no waves, the player on the defender's side.
    pub fn assault(
        squads: Vec<SquadGroup>,
        home: PerSide<Vec2>,
        territory: PerSide<Vec<String>>,
    ) -> MissionSetup {
        MissionSetup {
            player: Side::Defender,
            home,
            territory,
            attack: Attack::default(),
            abilities: AbilitiesDef::default(),
            briefing: None,
            objective: None,
            score: None,
            start: Start::Assault { squads },
        }
    }

    /// The squads a battle starts with (none for a mission that starts in prep).
    pub fn squads(&self) -> &[SquadGroup] {
        match &self.start {
            Start::Assault { squads } => squads,
            Start::Prep(_) => &[],
        }
    }

    /// Checks the homes, the territory, the start and the attack against the content and
    /// the map, and returns the mission and the groups to spawn now. Whether there's room
    /// for a group is checked by spawning it (`forces::spawn_groups`), each wave on a
    /// scratch copy at its entries. Fails with the first problem `check` finds.
    pub fn validate(
        &self,
        content: &Content,
        map: &Map,
    ) -> Result<(Mission, Vec<Group>), FieldError> {
        self.resolve(content, map)
            .map_err(|mut problems| problems.swap_remove(0))
    }

    /// Every problem with the setup, in the order `validate` meets them: one per part
    /// (homes, territory, start, attack, abilities, briefing, objective), skipping a check
    /// whose inputs already failed. Empty when it's valid.
    pub fn check(&self, content: &Content, map: &Map) -> Vec<FieldError> {
        self.resolve(content, map).err().unwrap_or_default()
    }

    fn resolve(
        &self,
        content: &Content,
        map: &Map,
    ) -> Result<(Mission, Vec<Group>), Vec<FieldError>> {
        let mut problems = Vec::new();
        keep(&mut problems, territory::home(&self.home, content, map));
        let starting = keep(&mut problems, territory::starting(&self.territory, map));
        let start = keep(
            &mut problems,
            match &self.start {
                Start::Assault { squads } => groups(squads, "start.squads", content, map)
                    .map(|groups| (assault_mission(self.player, self.home, map), groups)),
                Start::Prep(prep) => prep_mission(self.player, self.home, prep, content, map)
                    .map(|mission| (mission, Vec::new())),
            },
        );
        let placed: u64 = start.as_ref().map_or(0, |(_, groups)| {
            groups
                .iter()
                .map(|g| u64::from(g.count) * u64::from(content.unit(g.unit).squad_size))
                .sum()
        });
        let attack = keep(
            &mut problems,
            attack::waves(&self.attack, placed, content, map),
        );
        if let (Some(attack), Some(starting)) = (&attack, &starting)
            && matches!(attack.commander, CommanderKind::Commanded(_))
            && starting.attacker.is_empty()
        {
            problems.push(FieldError::new(
                "territory.attacker",
                "a doctrine needs ground to stage on",
            ));
        }
        let abilities = keep(
            &mut problems,
            abilities::abilities(
                &self.abilities,
                content,
                &abilities::Context {
                    map,
                    player: self.player,
                    sells: start.as_ref().map(|(m, _)| m.structures.as_slice()),
                },
            ),
        );
        if let Some(b) = &self.briefing {
            keep(&mut problems, objective::briefing(b));
        }
        let objective = match (&starting, &attack) {
            (Some(starting), Some(attack)) => keep(
                &mut problems,
                objective::objective(
                    self.objective.as_ref(),
                    self.score.as_ref(),
                    &objective::Context {
                        player: self.player,
                        prep: matches!(self.start, Start::Prep(_)),
                        waves: attack.waves.len(),
                        starting,
                        map,
                    },
                ),
            ),
            _ => None,
        };
        let (
            Some(starting),
            Some((mut mission, groups)),
            Some(attack),
            Some(abilities),
            Some(objective),
        ) = (starting, start, attack, abilities, objective)
        else {
            return Err(problems);
        };
        if !problems.is_empty() {
            return Err(problems);
        }
        mission.starting = starting;
        mission.waves = attack.waves;
        mission.interval = attack.interval;
        mission.fronts = attack.fronts;
        mission.commander = attack.commander;
        mission.abilities = abilities;
        mission.briefing.clone_from(&self.briefing);
        mission.objective = objective;
        Ok((mission, groups))
    }
}

/// The value of a check that passed; a failed one's problem joins `problems`.
fn keep<T>(problems: &mut Vec<FieldError>, result: Result<T, FieldError>) -> Option<T> {
    result.map_err(|e| problems.push(e)).ok()
}

/// A battle with both sides placed: no prep, nothing for sale, the assault from tick 0.
fn assault_mission(player: Side, home: PerSide<Vec2>, map: &Map) -> Mission {
    Mission {
        player,
        opens: Phase::Assault {
            since: crate::core::clock::Tick(0),
        },
        budget: 0,
        deploy_sectors: Vec::new(),
        deploy: Grid::new(
            map.terrain.width(),
            map.terrain.height(),
            map.cell_size(),
            false,
        ),
        units: Vec::new(),
        structures: Vec::new(),
        limits: Vec::new(),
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
    }
}

fn prep_mission(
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
        structures.push(s);
    }
    let limits = limits(&prep.limits, &structures, content)?;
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

/// The prep's limits, resolved, in the order of `sold`: each names a structure for sale of
/// one piece (a limit counts pieces), and at least one of it (a structure the player may
/// not have isn't sold).
fn limits(
    limits: &BTreeMap<String, u32>,
    sold: &[StructureDefId],
    content: &Content,
) -> Result<Vec<(StructureDefId, u32)>, FieldError> {
    for (id, &most) in limits {
        let field = format!("start.limits.{id}");
        let Some(s) = content.structure_id(id) else {
            return Err(FieldError::new(
                field,
                format!("unknown structure \"{id}\""),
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
        if most == 0 {
            return Err(FieldError::new(
                field,
                "must be at least 1 (to sell none, leave it out of start.structures)",
            ));
        }
    }
    Ok(sold
        .iter()
        .filter_map(|&s| limits.get(&content.structure(s).id).map(|&most| (s, most)))
        .collect())
}

/// Checks each group and resolves its unit. `path` is where the list is (`start.squads`).
fn groups(
    list: &[SquadGroup],
    path: &str,
    content: &Content,
    map: &Map,
) -> Result<Vec<Group>, FieldError> {
    let mut out = Vec::with_capacity(list.len());
    let mut total: u64 = 0;
    for (i, group) in list.iter().enumerate() {
        let field = |name: &str| format!("{path}[{i}].{name}");
        let Some(unit) = content.unit_id(&group.unit) else {
            return Err(FieldError::new(
                field("unit"),
                format!("unknown unit \"{}\"", group.unit),
            ));
        };
        if group.count == 0 {
            return Err(FieldError::new(field("count"), "must be at least 1"));
        }
        if content.unit(unit).mobility.emplaced() {
            return Err(FieldError::new(
                field("unit"),
                format!(
                    "{} is placed facing a way: put it in start.defense",
                    content.unit(unit).name
                ),
            ));
        }
        let Some(kind) = map.ground_kind_at(group.at) else {
            return Err(FieldError::new(
                field("at"),
                format!("({}, {}) is outside the map", group.at.x, group.at.y),
            ));
        };
        let class = content.class_of(unit);
        if !class.passable(kind) {
            return Err(FieldError::new(
                field("at"),
                format!("{} can't stand on {}", class.name, kind.name()),
            ));
        }
        if let Some(to) = group.order.to()
            && map.ground_kind_at(to).is_none()
        {
            return Err(FieldError::new(
                field("order.to"),
                format!("({}, {}) is outside the map", to.x, to.y),
            ));
        }
        match group.order {
            SquadOrder::Garrison { building } => {
                crate::orders::can_garrison(content.unit(unit), building, map)
                    .map_err(|problem| FieldError::new(field("order.building"), problem))?;
            }
            SquadOrder::HoldZone { .. } => {
                return Err(FieldError::new(
                    field("order"),
                    "a setup has no zones to hold",
                ));
            }
            SquadOrder::Construct { .. } => {
                return Err(FieldError::new(
                    field("order"),
                    "a setup has nothing laid out to build",
                ));
            }
            SquadOrder::Wire { bridge } => {
                crate::orders::can_wire(content, unit, bridge, map)
                    .map_err(|problem| FieldError::new(field("order.bridge"), problem))?;
            }
            SquadOrder::Emplaced { .. } => {
                return Err(FieldError::new(
                    field("order"),
                    "an emplaced gun is placed in start.defense",
                ));
            }
            SquadOrder::Hold | SquadOrder::MoveTo { .. } | SquadOrder::Assault { .. } => {}
        }
        total += u64::from(group.count) * u64::from(content.unit(unit).squad_size);
        out.push(Group {
            unit,
            side: group.side,
            at: group.at,
            faces: group.order.to().unwrap_or(map.bounds().center()),
            count: group.count,
            order: group.order,
            front: FrontId::MAIN,
        });
    }
    if total > u64::from(MAX_AGENTS) {
        return Err(FieldError::new(
            path,
            format!("{total} agents is more than the maximum of {MAX_AGENTS}"),
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
