//! A mission on a map, checked the way the game starts it: the content and the map load,
//! the setup's checks (`MissionSetup::check`, one problem per part), and, when those pass,
//! the prep's defense and each side's assets placed by starting the simulation. Each problem names its field
//! (`attack.waves[1].groups[0].from`) and, for a name that isn't known, the names that are.
//! The editor (through map-wasm) and `harness mission check` share it.

use std::fmt;

use serde::Serialize;
use sim::content::Content;
use sim::map::Map;
use sim::setup::{FieldError, SetupError};
use sim::{ContentDef, MapDef, MissionSetup, Sim, Start};

use crate::analysis::lint::LintRules;
use crate::analysis::walk;
use crate::problem::Severity;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct MissionProblem {
    pub severity: Severity,
    /// The setup's field, as a path (`start.deploy[0]`); `content` or `map` when those
    /// don't load.
    pub field: String,
    pub message: String,
    /// What would fit there, e.g. `sectors: West road, Old town`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

impl MissionProblem {
    pub fn error(field: impl Into<String>, message: impl Into<String>) -> MissionProblem {
        MissionProblem {
            severity: Severity::Error,
            field: field.into(),
            message: message.into(),
            hint: None,
        }
    }

    pub fn warning(field: impl Into<String>, message: impl Into<String>) -> MissionProblem {
        MissionProblem {
            severity: Severity::Warning,
            ..MissionProblem::error(field, message)
        }
    }

    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }
}

impl fmt::Display for MissionProblem {
    /// `error: mission › start.deploy[0]: no sector named "X" (sectors: A, B)`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let severity = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        write!(f, "{severity}: mission › {}: {}", self.field, self.message)?;
        if let Some(hint) = &self.hint {
            write!(f, " ({hint})")?;
        }
        Ok(())
    }
}

/// Every problem with `setup` on `map`, errors first in the order the game meets them, then
/// the warnings (`rules`: the map style's `lint`).
pub fn check(
    content: &ContentDef,
    map: &MapDef,
    setup: &MissionSetup,
    rules: &LintRules,
) -> Vec<MissionProblem> {
    let loaded = match Content::load(content) {
        Ok(c) => c,
        Err(problems) => {
            return problems
                .iter()
                .map(|p| MissionProblem::error("content", p.to_string()))
                .collect();
        }
    };
    let Ok(world_map) = Map::load(map) else {
        return vec![MissionProblem::error(
            "map",
            format!("\"{}\" has errors; check the map first", map.name),
        )];
    };
    let mut problems: Vec<MissionProblem> = setup
        .check(&loaded, &world_map)
        .into_iter()
        .map(|e| located(e, content, &world_map))
        .collect();
    let assets = sim::forces::Side::BOTH
        .iter()
        .any(|&s| setup.abilities.of(s).is_some_and(|a| !a.assets.is_empty()));
    if problems.is_empty()
        && (assets || matches!(&setup.start, Start::Prep(p) if !p.defense.is_empty()))
        && let Err(e) = Sim::new(content, map, setup, 0)
    {
        problems.push(match e {
            SetupError::Setup(e) => located(e, content, &world_map),
            other => MissionProblem::error("start.defense", other.to_string()),
        });
    }
    if problems.is_empty() {
        problems.extend(deploy_near_entries(setup, &world_map, rules));
        problems.extend(guns_out_of_reach(setup, &loaded, &world_map));
    }
    problems
}

/// An attacker's ability whose placed assets reach no deployment sector (plan M15): its
/// guns would never fire on the defense.
fn guns_out_of_reach(setup: &MissionSetup, content: &Content, map: &Map) -> Vec<MissionProblem> {
    let (Start::Prep(prep), Some(def)) = (&setup.start, &setup.abilities.attacker) else {
        return Vec::new();
    };
    let deploy: Vec<sim::core::math::Vec2> = {
        let grid = map.sectors.grid();
        (0..grid.len())
            .map(|i| grid.cell_at(i))
            .filter(|&c| prep.deploy.contains(&map.sectors.get(*grid.get(c)).name))
            .map(|c| map.cell_center(c))
            .collect()
    };
    let mut out = Vec::new();
    for (i, id) in def.uses.iter().enumerate() {
        let Some(assets) = content
            .ability_id(id)
            .and_then(|a| content.ability(a).assets.as_ref())
        else {
            continue;
        };
        let centers: Vec<sim::core::math::Vec2> = def
            .assets
            .iter()
            .filter_map(|s| {
                let kind = content.structure_id(s.structure())?;
                let sim::setup::DefenseStructure::Piece(p) = s else {
                    return None;
                };
                if !assets.of_kind(kind) {
                    return None;
                }
                let footprint = content.structure(kind).piece_at(p.at, p.turned).ok()?;
                Some(map.footprint_center(&footprint))
            })
            .collect();
        let reaches = centers
            .iter()
            .any(|&gun| deploy.iter().any(|&c| assets.reaches(gun, c)));
        if !centers.is_empty() && !reaches {
            out.push(MissionProblem::warning(
                format!("abilities.attacker.use[{i}]"),
                format!(
                    "{}: no placed asset reaches a deployment sector; it never fires on the defense",
                    content.ability(content.ability_id(id).expect("checked")).name
                ),
            ));
        }
    }
    out
}

/// Deployment sectors a short walk from an entry the attack uses: the enemy would arrive in
/// the middle of the defense.
fn deploy_near_entries(setup: &MissionSetup, map: &Map, rules: &LintRules) -> Vec<MissionProblem> {
    let Start::Prep(prep) = &setup.start else {
        return Vec::new();
    };
    let walkable = walk::on_foot(map);
    let ground = map.ground();
    let grid = map.sectors.grid();
    let cell = f64::from(ground.cell_size());
    let mut out = Vec::new();
    for entry in &map.entries {
        let used = setup
            .attack
            .waves
            .iter()
            .any(|w| w.groups.iter().any(|g| g.from == entry.name));
        if !used {
            continue;
        }
        let cost = walk::walk(&walkable, ground.cell_of(entry.at));
        for (i, name) in prep.deploy.iter().enumerate() {
            let nearest = (0..grid.len())
                .filter(|&c| map.sectors.get(*grid.get(grid.cell_at(c))).name == *name)
                .map(|c| cost[c])
                .min()
                .and_then(|c| walk::meters(c, cell));
            if let Some(m) = nearest
                && m < rules.entry_to_deploy
            {
                out.push(MissionProblem::warning(
                    format!("start.deploy[{i}]"),
                    format!(
                        "\"{name}\" is {m:.0} m on foot from the entry \"{}\"; under {} m the enemy arrives in the defense",
                        entry.name, rules.entry_to_deploy
                    ),
                ));
            }
        }
    }
    out
}

fn located(e: FieldError, content: &ContentDef, map: &Map) -> MissionProblem {
    let hint = hint(&e.field, content, map);
    MissionProblem {
        hint,
        ..MissionProblem::error(e.field, e.problem)
    }
}

/// The names that fit a field that names something.
fn hint(field: &str, content: &ContentDef, map: &Map) -> Option<String> {
    let list = |what: &str, names: Vec<String>| Some(format!("{what}: {}", names.join(", ")));
    let leaf = field.rsplit('.').next().unwrap_or(field);
    if field.starts_with("territory")
        || field.starts_with("start.deploy")
        || field.starts_with("objective.keep")
    {
        return list(
            "sectors",
            map.sectors.iter().map(|(_, s)| s.name.clone()).collect(),
        );
    }
    if leaf == "from" {
        return list(
            "entries",
            map.entries.iter().map(|e| e.name.clone()).collect(),
        );
    }
    if leaf == "unit" || field.starts_with("start.units") {
        return list(
            "units",
            content.units.iter().map(|u| u.id.clone()).collect(),
        );
    }
    if field.starts_with("start.structures") {
        return list(
            "structures",
            content.structures.iter().map(|s| s.id.clone()).collect(),
        );
    }
    if field.starts_with("objective.bridges") || leaf == "bridge" {
        return list(
            "bridges",
            map.destructibles()
                .iter()
                .filter(|d| matches!(d.kind, sim::map::DestructibleKind::Bridge))
                .map(|d| d.name.clone())
                .collect(),
        );
    }
    if leaf == "doctrine" {
        return list(
            "doctrines",
            content.doctrines.iter().map(|d| d.id.clone()).collect(),
        );
    }
    if field.starts_with("abilities") && field.contains("use") {
        return list(
            "abilities",
            content.abilities.iter().map(|a| a.id.clone()).collect(),
        );
    }
    if field.starts_with("home") {
        let b = map.bounds();
        return Some(format!(
            "a point on open ground inside the map's {} × {} m",
            b.width, b.height
        ));
    }
    None
}
