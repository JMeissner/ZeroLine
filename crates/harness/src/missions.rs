//! `harness mission`: missions for any map. A mission lives in
//! `content/missions/<map>/<id>.json`, the folder naming its map; the shipped maps' missions
//! sit directly in `content/missions/` and start with the map's name
//! (`river-town-bridges.json`).
//!
//! `new` writes the starter mission (`content/missions/starter.json`) for a built map,
//! `check` lists every problem (`mission › field: problem (hint)`), `describe` says what it
//! asks for in words, and `schema` writes `content/missions/mission.schema.json`.

mod describe;

use std::path::{Path, PathBuf};

use clap::Subcommand;
use map_source::analysis::lint::LintRules;
use map_source::mission::MissionProblem;
use sim::map::Map;
use sim::setup::{StarterTemplate, starter};
use sim::{MissionSetup, Start};

use crate::hash::{load_content, load_json};

/// The schema's file, beside the missions.
pub const SCHEMA: &str = "content/missions/mission.schema.json";

#[derive(Subcommand)]
pub enum MissionCommand {
    /// Write a new mission for a built map: content/missions/<map>/<id>.json, made from
    /// content/missions/starter.json.
    New {
        /// The map's name (content/maps/<map>.json).
        map: String,
        /// The mission's id: lowercase words joined by `-`.
        id: String,
        #[arg(long, default_value = "content")]
        content: PathBuf,
    },
    /// Print every problem with a mission; fail if there's an error.
    Check {
        /// A mission file (content/missions/<map>/<id>.json).
        path: Option<PathBuf>,
        /// Every mission: content/missions/*/*.json and the shipped maps' missions.
        #[arg(long)]
        all: bool,
        /// The map, when the mission's folder doesn't name it.
        #[arg(long)]
        map: Option<PathBuf>,
        #[arg(long, default_value = "content")]
        content: PathBuf,
    },
    /// Describe a mission in words: sides, sectors, waves, budget, objective.
    Describe {
        path: PathBuf,
        #[arg(long)]
        map: Option<PathBuf>,
        #[arg(long, default_value = "content")]
        content: PathBuf,
    },
    /// Write the mission format's JSON Schema.
    Schema {
        #[arg(long, default_value = SCHEMA)]
        out: PathBuf,
        /// Don't write; fail if the file differs.
        #[arg(long)]
        check: bool,
    },
}

/// Runs a `mission` subcommand. Returns whether it succeeded.
pub fn run(command: &MissionCommand) -> bool {
    let result = match command {
        MissionCommand::New { map, id, content } => new(map, id, content),
        MissionCommand::Check {
            path,
            all,
            map,
            content,
        } => check(path.as_deref(), *all, map.as_deref(), content),
        MissionCommand::Describe { path, map, content } => {
            describe::run(path, map.as_deref(), content)
        }
        MissionCommand::Schema { out, check } => schema(out, *check),
    };
    result.unwrap_or_else(|e| {
        eprintln!("{e}");
        false
    })
}

/// The map a mission plays on: `given`, or the one its folder names
/// (`<content>/missions/<map>/<id>.json` → `<content>/maps/<map>.json`), or for a shipped
/// map's mission the one its name starts with.
pub fn map_of(given: Option<&Path>, mission: &Path, content: &Path) -> Result<PathBuf, String> {
    if let Some(map) = given {
        return Ok(map.to_path_buf());
    }
    let folder = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned());
    let parent = mission.parent();
    let grand = parent.and_then(Path::parent);
    if let (Some(name), Some("missions")) =
        (parent.and_then(folder), grand.and_then(folder).as_deref())
    {
        return Ok(content.join("maps").join(format!("{name}.json")));
    }
    let stem = folder(mission).unwrap_or_default();
    if let Some(map) = shipped(content)
        .into_iter()
        .find(|m| stem == format!("{m}.json") || stem.starts_with(&format!("{m}-")))
    {
        return Ok(content.join("maps").join(format!("{map}.json")));
    }
    Err(format!(
        "{}: no map; put it in content/missions/<map>/ or give --map",
        display(mission)
    ))
}

/// The maps that ship with the game (`content/shipped.json`).
pub fn shipped(content: &Path) -> Vec<String> {
    #[derive(serde::Deserialize)]
    struct Shipped {
        maps: Vec<String>,
    }
    load_json::<Shipped>(&content.join("shipped.json")).map_or_else(|_| Vec::new(), |s| s.maps)
}

/// A mission's id or a map's name: lowercase words joined by `-`.
fn is_name(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('-')
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn new(map: &str, id: &str, content: &Path) -> Result<bool, String> {
    if !is_name(map) || !is_name(id) {
        return Err("a map's name and a mission's id are lowercase words joined by -".into());
    }
    let def = load_json(&content.join("maps").join(format!("{map}.json")))
        .map_err(|e| format!("{e} (build the map first: harness map build)"))?;
    let loaded = Map::load(&def).map_err(|_| format!("{map} has errors: harness map check"))?;
    let template: StarterTemplate = load_json(&content.join("missions/starter.json"))?;
    let mut setup = starter(&loaded, &template);
    if let Some(b) = &mut setup.briefing {
        b.name = title(id);
    }
    let dir = content.join("missions").join(map);
    let file = dir.join(format!("{id}.json"));
    if file.exists() {
        return Err(format!("{} exists; pick another id", display(&file)));
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", display(&dir)))?;
    std::fs::write(&file, mission_json(&setup)).map_err(|e| format!("{}: {e}", display(&file)))?;
    println!("wrote {}", display(&file));
    Ok(true)
}

/// `hold-the-bridge` → `Hold the bridge`.
fn title(id: &str) -> String {
    let words = id.replace('-', " ");
    let mut chars = words.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// A mission file's text: pretty JSON with a trailing newline.
pub fn mission_json(setup: &MissionSetup) -> String {
    let mut text = serde_json::to_string_pretty(setup).expect("a setup always serializes");
    text.push('\n');
    text
}

fn check(
    path: Option<&Path>,
    all: bool,
    map: Option<&Path>,
    content: &Path,
) -> Result<bool, String> {
    let files = match (path, all) {
        (Some(p), false) => vec![p.to_path_buf()],
        (None, true) => every_mission(content),
        _ => return Err("give a mission file or --all".into()),
    };
    let def = load_content(content)?;
    let rules = lint_rules(content)?;
    let mut ok = true;
    for file in &files {
        let problems = match problems(file, map, content, &def, &rules) {
            Ok(p) => p,
            Err(e) => vec![MissionProblem::error("", e)],
        };
        print!("{}", report(&display(file), &problems));
        ok &= problems.iter().all(|p| !p.is_error());
    }
    if all {
        println!("{} missions checked", files.len());
    }
    Ok(ok)
}

/// A mission's problems, with its example defense (`<id>.example.json`) placed if it has
/// one, as the game's Load example defense places it.
fn problems(
    file: &Path,
    map: Option<&Path>,
    content: &Path,
    def: &sim::ContentDef,
    rules: &LintRules,
) -> Result<Vec<MissionProblem>, String> {
    let mut setup: MissionSetup = load_json(file)?;
    let map = load_json(&map_of(map, file, content)?)?;
    let mut problems = map_source::mission::check(def, &map, &setup, rules);
    let example = file.with_extension("example.json");
    if problems.iter().all(|p| !p.is_error())
        && example.exists()
        && let Start::Prep(prep) = &mut setup.start
    {
        prep.defense = load_json(&example)?;
        problems.extend(
            map_source::mission::check(def, &map, &setup, rules)
                .into_iter()
                .map(|mut p| {
                    p.field = format!("{} › {}", display(&example), p.field);
                    p
                }),
        );
    }
    Ok(problems)
}

/// The map style's lint thresholds (`<content>/map-style.json`).
pub fn lint_rules(content: &Path) -> Result<LintRules, String> {
    let path = content.join("map-style.json");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", display(&path)))?;
    Ok(map_source::parse_style(&text)?.lint)
}

/// Every mission file: `missions/<map>/<id>.json` (not examples) and the shipped maps'
/// missions (`missions/<map>*.json` that read as a mission), sorted.
fn every_mission(content: &Path) -> Vec<PathBuf> {
    let dir = content.join("missions");
    let mut files = Vec::new();
    let entries = |d: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(d).map_or_else(
            |_| Vec::new(),
            |r| r.filter_map(Result::ok).map(|e| e.path()).collect(),
        )
    };
    let shipped = shipped(content);
    for path in entries(&dir) {
        let name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        if path.is_dir() {
            files.extend(entries(&path).into_iter().filter(|f| is_mission_file(f)));
        } else if is_mission_file(&path)
            && shipped.iter().any(|m| name.starts_with(m.as_str()))
            && load_json::<MissionSetup>(&path).is_ok()
        {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn is_mission_file(p: &Path) -> bool {
    let name = p.to_string_lossy();
    name.ends_with(".json") && !name.ends_with(".example.json") && !name.ends_with(".schema.json")
}

/// `content/missions/a/b.json: 1 error` and an indented line per problem.
fn report(file: &str, problems: &[MissionProblem]) -> String {
    let errors = problems.iter().filter(|p| p.is_error()).count();
    let warnings = problems.len() - errors;
    let count = |n: usize, what: &str| match n {
        1 => format!("1 {what}"),
        n => format!("{n} {what}s"),
    };
    let summary = match (errors, warnings) {
        (0, 0) => "no problems".to_owned(),
        (e, 0) => count(e, "error"),
        (0, w) => count(w, "warning"),
        (e, w) => format!("{}, {}", count(e, "error"), count(w, "warning")),
    };
    let mut out = format!("{file}: {summary}\n");
    for p in problems {
        out.push_str("  ");
        out.push_str(&p.to_string());
        out.push('\n');
    }
    out
}

/// The mission format's schema, with a trailing newline.
pub fn schema_text() -> String {
    let mut schema = schemars::schema_for!(MissionSetup);
    schema.insert("title".into(), "ZeroLine mission".into());
    schema.insert(
        "description".into(),
        "content/missions/<map>/<id>.json. Generated by `harness mission schema` from \
         crates/sim/src/setup.rs; don't edit. Names (sectors, entries, bridges) are the map's; \
         ids (units, structures, abilities, doctrines) the content's."
            .into(),
    );
    let mut text = serde_json::to_string_pretty(&schema).expect("a schema always serializes");
    text.push('\n');
    text
}

fn schema(out: &Path, check: bool) -> Result<bool, String> {
    let text = schema_text();
    if check {
        if std::fs::read(out).unwrap_or_default() == text.as_bytes() {
            println!("{}: up to date", display(out));
            return Ok(true);
        }
        eprintln!("{} out of date; run harness mission schema", display(out));
        return Ok(false);
    }
    std::fs::write(out, text).map_err(|e| format!("{}: {e}", display(out)))?;
    println!("wrote {}", display(out));
    Ok(true)
}

/// A path with forward slashes, so messages look the same on every OS.
fn display(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

#[cfg(test)]
mod tests;
