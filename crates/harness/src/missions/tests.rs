use super::*;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn the_map_comes_from_the_folder_or_the_shipped_name() {
    let content = root().join("content");
    let folder = map_of(
        None,
        &content.join("missions/test-valley/hold.json"),
        &content,
    )
    .unwrap();
    assert!(
        folder.ends_with("maps/test-valley.json"),
        "{}",
        folder.display()
    );
    let shipped = map_of(
        None,
        &content.join("missions/river-town-bridges.json"),
        &content,
    )
    .unwrap();
    assert!(
        shipped.ends_with("maps/river-town.json"),
        "{}",
        shipped.display()
    );
    assert!(map_of(None, Path::new("elsewhere/x.json"), &content).is_err());
    let given = map_of(Some(Path::new("m.json")), Path::new("x.json"), &content).unwrap();
    assert_eq!(given, PathBuf::from("m.json"));
}

#[test]
fn ids_and_titles() {
    assert!(is_name("hold-the-bridge"));
    assert!(!is_name("Hold") && !is_name("-x") && !is_name(""));
    assert_eq!(title("hold-the-bridge"), "Hold the bridge");
}

#[test]
fn every_mission_finds_river_towns_and_skips_the_rest() {
    let files = every_mission(&root().join("content"));
    let names: Vec<String> = files
        .iter()
        .map(|f| f.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert!(names.contains(&"river-town.json".to_owned()), "{names:?}");
    assert!(
        names.contains(&"river-town-bridges.json".to_owned()),
        "{names:?}"
    );
    assert!(
        !names
            .iter()
            .any(|n| n.contains("example") || n.contains("defense")),
        "{names:?}"
    );
}

#[test]
fn river_town_missions_have_no_problems_and_a_broken_one_lists_each() {
    let content = root().join("content");
    let def = load_content(&content).unwrap();
    let town = content.join("missions/river-town.json");
    let rules = lint_rules(&content).unwrap();
    let problems = problems(&town, None, &content, &def, &rules).unwrap();
    assert_eq!(problems, Vec::new());
    let mut setup: MissionSetup = load_json(&town).unwrap();
    setup.territory.defender[0] = "Nowhere".into();
    setup.attack.doctrine = Some("blitz".into());
    let map: sim::MapDef = load_json(&content.join("maps/river-town.json")).unwrap();
    let lines: Vec<String> = map_source::mission::check(&def, &map, &setup, &rules)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].starts_with(
            "error: mission › territory.defender[0]: no sector named \"Nowhere\" (sectors: "
        ),
        "{lines:?}"
    );
    assert!(
        lines[1].contains("attack.doctrine: no doctrine \"blitz\" (doctrines: steamroller"),
        "{lines:?}"
    );
}

#[test]
fn a_river_town_gun_that_reaches_no_deployment_sector_is_warned_about() {
    let content = root().join("content");
    let mut def = load_content(&content).unwrap();
    let rules = lint_rules(&content).unwrap();
    let setup: MissionSetup = load_json(&content.join("missions/river-town.json")).unwrap();
    let map: sim::MapDef = load_json(&content.join("maps/river-town.json")).unwrap();
    let barrage = def
        .abilities
        .iter_mut()
        .find(|a| a.id == "artillery_barrage")
        .unwrap();
    barrage.assets.as_mut().unwrap().reach = sim::content::ReachDef::Within { range: 100.0 };
    let lines: Vec<String> = map_source::mission::check(&def, &map, &setup, &rules)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        lines,
        [
            "warning: mission › abilities.attacker.use[0]: Artillery barrage: no placed asset reaches a deployment sector; it never fires on the defense"
        ]
    );
}

#[test]
fn the_checked_in_schema_is_up_to_date() {
    let on_disk = std::fs::read_to_string(root().join(SCHEMA)).unwrap_or_default();
    assert!(
        on_disk.replace("\r\n", "\n") == schema_text(),
        "{SCHEMA} is out of date: run harness mission schema"
    );
}
