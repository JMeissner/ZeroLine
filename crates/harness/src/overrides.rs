//! `--set <path>=<value>`: content overrides for tuning. The content files are loaded as
//! JSON values, each override sets one path, and only then is the content deserialized and
//! validated as usual. No Rust code here knows any field.
//!
//! A path starts with the file's name without `.json` (`weapons`, `units`, `combat`, …) or
//! `mission`, then names keys of objects and entries of arrays. An array entry is found by
//! its `id` (`weapons.at_launcher.range`), or by its index (`mission.attack.waves.0.interval`).
//! The value is JSON (`150`, `true`, `"armor"`, `[1, 2]`); anything that isn't JSON is a
//! string (`--set weapons.rifle.prefers=armor`).

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;
use sim::{ContentDef, MissionSetup};

/// The content files, in the order `load_content` reads them.
pub const FILES: [&str; 11] = [
    "units",
    "weapons",
    "movement",
    "combat",
    "behavior",
    "structures",
    "orders",
    "territory",
    "doctrines",
    "abilities",
    "air",
];

/// One `--set`: a dotted path and the value it gets.
#[derive(Clone, Debug, PartialEq)]
pub struct Set {
    pub path: Vec<String>,
    pub value: Value,
}

impl Set {
    /// `--set weapons.at_launcher.range=150`.
    pub fn parse(s: &str) -> Result<Set, String> {
        let (path, value) = s
            .split_once('=')
            .ok_or_else(|| format!("--set takes <path>=<value>, got {s}"))?;
        let path: Vec<String> = path.split('.').map(str::to_owned).collect();
        if path.len() < 2 || path.iter().any(String::is_empty) {
            return Err(format!("--set: {s}: a path is <file>.<key>…"));
        }
        let value = serde_json::from_str(value).unwrap_or_else(|_| Value::String(value.into()));
        Ok(Set { path, value })
    }

    /// The path as written: `weapons.at_launcher.range`.
    pub fn name(&self) -> String {
        self.path.join(".")
    }

    /// The value as written, for a sweep's rows: `150`, `armor`.
    pub fn shown(&self) -> String {
        match &self.value {
            Value::String(s) => s.clone(),
            v => v.to_string(),
        }
    }
}

/// The content files in `dir` as JSON values, by name.
pub fn content_values(dir: &Path) -> Result<BTreeMap<String, Value>, String> {
    FILES
        .iter()
        .map(|f| {
            Ok((
                (*f).to_owned(),
                crate::hash::load_json(&dir.join(format!("{f}.json")))?,
            ))
        })
        .collect()
}

/// The content and mission with every override applied, in order.
pub fn apply(
    content: &BTreeMap<String, Value>,
    mission: &Value,
    sets: &[Set],
) -> Result<(ContentDef, MissionSetup), String> {
    let mut content = content.clone();
    let mut mission = mission.clone();
    for set in sets {
        let root = match set.path[0].as_str() {
            "mission" => &mut mission,
            file => content.get_mut(file).ok_or_else(|| {
                format!(
                    "--set {}: no content file {file} (one of {} or mission)",
                    set.name(),
                    FILES.join(", ")
                )
            })?,
        };
        let slot = find(root, &set.path[1..])
            .map_err(|at| format!("--set {}: {}.{at} isn't there", set.name(), set.path[0]))?;
        *slot = set.value.clone();
    }
    let c = &mut content;
    let content = ContentDef {
        units: file(c, "units")?,
        weapons: file(c, "weapons")?,
        movement: file(c, "movement")?,
        combat: file(c, "combat")?,
        behavior: file(c, "behavior")?,
        structures: file(c, "structures")?,
        orders: file(c, "orders")?,
        territory: file(c, "territory")?,
        doctrines: file(c, "doctrines")?,
        abilities: file(c, "abilities")?,
        air: file(c, "air")?,
    };
    let mission = serde_json::from_value(mission).map_err(|e| format!("the mission: {e}"))?;
    Ok((content, mission))
}

/// Takes one file's value out of `content` and deserializes it.
fn file<T: serde::de::DeserializeOwned>(
    content: &mut BTreeMap<String, Value>,
    name: &str,
) -> Result<T, String> {
    let value = content.remove(name).unwrap_or(Value::Null);
    serde_json::from_value(value).map_err(|e| format!("{name}.json: {e}"))
}

/// The value at `path` under `root`, or the path up to the first key that isn't there.
fn find<'a>(root: &'a mut Value, path: &[String]) -> Result<&'a mut Value, String> {
    let mut here = root;
    for (i, key) in path.iter().enumerate() {
        let missing = || path[..=i].join(".");
        here = match here {
            Value::Object(map) => map.get_mut(key).ok_or_else(missing)?,
            Value::Array(items) => {
                let by_id = items
                    .iter()
                    .position(|v| v.get("id").and_then(Value::as_str) == Some(key.as_str()));
                let index = by_id.or_else(|| key.parse::<usize>().ok());
                match index {
                    Some(i) if i < items.len() => &mut items[i],
                    _ => return Err(missing()),
                }
            }
            _ => return Err(missing()),
        };
    }
    Ok(here)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn shipped() -> (BTreeMap<String, Value>, Value) {
        let content = content_values(&root().join("content")).unwrap();
        let mission =
            crate::hash::load_json(&root().join("content/missions/river-town.json")).unwrap();
        (content, mission)
    }

    #[test]
    fn a_set_parses_its_value_as_json_or_as_a_string() {
        let s = Set::parse("weapons.at_launcher.range=150").unwrap();
        assert_eq!(s.path, ["weapons", "at_launcher", "range"]);
        assert_eq!(s.value, Value::from(150));
        assert_eq!(
            Set::parse("weapons.rifle.prefers=armor").unwrap().shown(),
            "armor"
        );
        assert!(Set::parse("weapons=1").is_err());
        assert!(Set::parse("weapons.rifle.range").is_err());
    }

    #[test]
    fn sets_a_nested_path_and_an_array_entry_by_id() {
        let (content, mission) = shipped();
        let sets = [
            Set::parse("weapons.at_launcher.range=150").unwrap(),
            Set::parse("units.at_team.squadSize=4").unwrap(),
            Set::parse("combat.suppression.pinned=0.9").unwrap(),
            Set::parse("mission.attack.waves.0.groups.0.count=9").unwrap(),
        ];
        let (c, m) = apply(&content, &mission, &sets).unwrap();
        let at = c.weapons.iter().find(|w| w.id == "at_launcher").unwrap();
        assert!((at.range - 150.0).abs() < 1e-6);
        assert_eq!(
            c.units
                .iter()
                .find(|u| u.id == "at_team")
                .unwrap()
                .squad_size,
            4
        );
        assert_eq!(m.attack.waves[0].groups[0].count, 9);
        // The others are as shipped.
        let rifle = c.weapons.iter().find(|w| w.id == "rifle").unwrap();
        assert!((rifle.range - 120.0).abs() < 1e-6);
    }

    #[test]
    fn a_wrong_path_names_itself() {
        let (content, mission) = shipped();
        let err = |s: &str| apply(&content, &mission, &[Set::parse(s).unwrap()]).unwrap_err();
        assert!(err("weapons.at_launcher.rnge=1").contains("weapons.at_launcher.rnge isn't there"));
        assert!(err("weapons.bazooka.range=1").contains("weapons.bazooka isn't there"));
        assert!(err("wepons.rifle.range=1").contains("no content file wepons"));
        // A value of the wrong type fails as the file would.
        assert!(err("weapons.rifle.range=\"far\"").contains("weapons.json"));
    }
}
