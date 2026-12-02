//! One small hand-written map per check.

use super::*;
use crate::map::def::{DestructibleDef, EntryDef, RallyPointDef, SectorDef, StagingPointDef};
use crate::testing::{TestMap, at, rect, river_town};
mod staging;

/// The problems of `def`, as `(subject, message)` text.
fn problems(def: &MapDef) -> Vec<String> {
    match validate(def) {
        Ok(()) => Vec::new(),
        Err(problems) => problems.iter().map(ToString::to_string).collect(),
    }
}

/// Asserts that `def` has a problem starting with `subject` and containing `phrase`.
#[track_caller]
fn assert_problem(def: &MapDef, subject: &str, phrase: &str) {
    let found = problems(def);
    assert!(
        found
            .iter()
            .any(|p| p.starts_with(subject) && p.contains(phrase)),
        "expected `{subject}` … `{phrase}`, got {found:#?}"
    );
}

/// `. . ~ ~ . .` across, 4 rows: a river down the middle, sectors A (west) and B (east).
fn river() -> TestMap {
    TestMap::rows(&["..~~..", "..~~..", "..~~..", "..~~.."])
        .sectors(&["AAABBB", "AAABBB", "AAABBB", "AAABBB"])
}

#[test]
fn a_valid_map_has_no_problems() {
    let def = river().bridge("Bridge", rect(1, 1, 4, 2)).build();
    assert_eq!(problems(&def), Vec::<String>::new());
}

#[test]
fn the_shipped_river_town_validates() {
    assert_eq!(problems(&river_town()), Vec::<String>::new());
}

#[test]
fn size() {
    let mut def = TestMap::open(4, 4).build();
    def.cell_size = 0.0;
    def.width = 0;
    def.name = " ".into();
    let found = problems(&def);
    assert_eq!(
        found,
        [
            "map: name is empty",
            "map: width must be between 1 and 1024, got 0",
            "map: cellSize must be between 0.5 and 10, got 0",
        ]
    );
}

#[test]
fn legend() {
    let mut def = TestMap::open(4, 4).build();
    def.legend[1].symbol = ".".into();
    def.legend[2].terrain = Terrain::Water;
    def.legend[4].symbol = "ff".into();
    assert_problem(&def, "map", "legend uses \".\" twice");
    assert_problem(&def, "map", "legend lists water twice");
    assert_problem(
        &def,
        "map",
        "legend symbol \"ff\" must be one printable ASCII character",
    );
}

#[test]
fn grids() {
    let mut def = TestMap::open(4, 3).build();
    def.terrain[1] = "..x".into();
    def.terrain[2] = ".x.x".into();
    def.sector_grid.pop();
    assert_problem(&def, "map", "terrain row 1 has 3 cells, expected 4");
    assert_problem(
        &def,
        "tile (1, 2)",
        "\"x\" is not in the legend (2 tiles use it)",
    );
    assert_problem(&def, "map", "sectorGrid has 2 rows, expected 3");

    let mut def = TestMap::open(4, 3).build();
    def.sector_grid[2] = "AAQA".into();
    assert_problem(&def, "tile (2, 2)", "\"Q\" is not a sector key");
}

#[test]
fn sector_keys_and_names() {
    let mut def = river().build();
    def.sectors.push(SectorDef {
        key: "A".into(),
        name: "Sector B".into(),
    });
    def.sectors.push(SectorDef {
        key: String::new(),
        name: "Keyless".into(),
    });
    assert_problem(&def, "sector \"Sector B\"", "name is used twice");
    assert_problem(
        &def,
        "sector \"Sector B\"",
        "uses key \"A\", like \"Sector A\"",
    );
    assert_problem(
        &def,
        "sector \"Keyless\"",
        "must be one printable ASCII character",
    );
}

#[test]
fn every_sector_has_cells() {
    let mut def = river().bridge("Bridge", rect(1, 1, 4, 2)).build();
    def.sectors.push(SectorDef {
        key: "C".into(),
        name: "Old town".into(),
    });
    assert_eq!(problems(&def), ["sector \"Old town\": no cells"]);
}

#[test]
fn sectors_are_contiguous() {
    let def = TestMap::open(5, 3)
        .sectors(&["AABAA", "AABAA", "ABBBA"])
        .build();
    // A's left part and its right part touch only through B.
    assert_eq!(
        problems(&def),
        ["sector \"Sector A\": split into 2 parts; a second part starts at tile (3, 0)"]
    );
}

#[test]
fn destructible_names_areas_and_values() {
    let mut def = TestMap::open(8, 8)
        .building("Mill", rect(0, 0, 2, 2), 4)
        .building("Mill house", rect(1, 1, 2, 2), 0)
        .building("Mill", rect(5, 5, 1, 1), 2)
        .building("Far", rect(7, 7, 2, 1), 2)
        .building("Flat", rect(4, 0, 0, 1), 2)
        .build();
    if let DestructibleDef::Building { hp, .. } = &mut def.destructibles[2] {
        *hp = 0.0;
    }
    assert_problem(&def, "destructible \"Mill house\"", "overlaps \"Mill\"");
    assert_problem(
        &def,
        "destructible \"Mill house\"",
        "capacity must be at least 1",
    );
    assert_problem(&def, "destructible \"Mill\"", "name is used twice");
    assert_problem(
        &def,
        "destructible \"Mill\"",
        "hp must be a positive number, got 0",
    );
    assert_problem(&def, "destructible \"Far\"", "lies partly outside the map");
    assert_problem(
        &def,
        "destructible \"Flat\"",
        "at least 1 × 1 cells, got 0 × 1",
    );
}

#[test]
fn a_bridge_spans_water_and_reaches_land() {
    // Too short on the east: its east end is the river.
    let def = river().bridge("North bridge", rect(1, 0, 2, 1)).build();
    assert_problem(
        &def,
        "destructible \"North bridge\"",
        "doesn't reach land on its east end",
    );

    // Over dry land.
    let def = river()
        .bridge("Dry", rect(0, 0, 1, 3))
        .bridge("Real", rect(1, 3, 4, 1))
        .build();
    assert_problem(&def, "destructible \"Dry\"", "has no water under it");
    assert_problem(
        &def,
        "destructible \"Dry\"",
        "its north end is at the map edge",
    );

    // Square, so it has no long axis.
    let def = river().bridge("Square", rect(2, 0, 2, 2)).build();
    assert_problem(
        &def,
        "destructible \"Square\"",
        "must be longer than it is wide",
    );

    // Reaching the east map edge.
    let def = TestMap::rows(&["..~~", "..~~"])
        .sectors(&["AABB", "AABB"])
        .bridge("Edge", rect(1, 0, 3, 1))
        .build();
    assert_problem(
        &def,
        "destructible \"Edge\"",
        "its east end is at the map edge",
    );
}

#[test]
fn a_bridge_landing_on_a_building_doesnt_reach_land() {
    let def = river()
        .bridge("Bridge", rect(1, 1, 4, 1))
        .building("Boathouse", rect(5, 0, 1, 2), 2)
        .build();
    assert_problem(
        &def,
        "destructible \"Bridge\"",
        "doesn't reach land on its east end",
    );
}

#[test]
fn a_building_isnt_on_water_or_a_ford() {
    let def = TestMap::rows(&["..~~..", "..ff..", "......"])
        .sectors(&["AAAAAA", "AAAAAA", "AAAAAA"])
        .building("Boathouse", rect(1, 0, 3, 2), 4)
        .build();
    assert_problem(
        &def,
        "destructible \"Boathouse\"",
        "4 of its cells are water or ford",
    );
}

#[test]
fn entries() {
    let mut def = river()
        .bridge("Bridge", rect(1, 1, 4, 2))
        .building("Church", rect(0, 3, 1, 1), 2)
        .entry("Forest track", at(5.0, 1.0))
        .entry("Off map", at(13.0, 1.0))
        .entry("Chapel", at(1.0, 7.0))
        .entry("Forest track", at(11.0, 1.0))
        .build();
    def.entries.push(EntryDef {
        name: String::new(),
        at: at(1.0, 1.0),
    });
    assert_problem(
        &def,
        "entry \"Forest track\"",
        "at tile (2, 0), which is water",
    );
    assert_problem(&def, "entry \"Forest track\"", "name is used twice");
    assert_problem(
        &def,
        "entry \"Off map\"",
        "at (13, 1) m, outside the map (12 × 8 m)",
    );
    assert_problem(
        &def,
        "entry \"Chapel\"",
        "at tile (0, 3), which is building \"Church\"",
    );
    assert_problem(&def, "map", "an entry has no name");

    let mut def = river().build();
    def.entries.clear();
    assert_problem(&def, "map", "has no entries");
}

#[test]
fn rally_points_stand_on_lasting_dry_ground() {
    let def = river()
        .bridge("Bridge", rect(1, 1, 4, 2))
        .building("Church", rect(0, 3, 1, 1), 2)
        .rally('A', at(5.0, 7.0))
        .rally('B', at(7.0, 3.0))
        .build();
    assert_eq!(
        problems(&def),
        [
            "rally point \"Rally A\": is on water, at tile (2, 3)",
            "rally point \"Rally B\": is on bridge \"Bridge\", at tile (3, 1)",
        ]
    );
    let mut def = river()
        .building("Church", rect(0, 3, 1, 1), 2)
        .rally('A', at(1.0, 7.0))
        .build();
    def.rally_points[1].at = at(13.0, 1.0);
    def.rally_points.push(RallyPointDef {
        name: String::new(),
        at: at(1.0, 1.0),
    });
    def.rally_points.push(RallyPointDef {
        name: "Rally A".into(),
        at: at(11.0, 1.0),
    });
    assert_problem(
        &def,
        "rally point \"Rally A\"",
        "is on building \"Church\", at tile (0, 3)",
    );
    assert_problem(
        &def,
        "rally point \"Rally B\"",
        "at (13, 1) m, outside the map (12 × 8 m)",
    );
    assert_problem(&def, "map", "a rally point has no name");
    assert_problem(&def, "rally point \"Rally A\"", "name is used twice");
}

#[test]
fn every_sector_has_one_rally_point() {
    let mut def = river().bridge("Bridge", rect(1, 1, 4, 2)).build();
    def.rally_points[1].at = at(1.0, 5.0);
    def.rally_points[1].name = "Market".into();
    def.rally_points[0].name = "Square".into();
    assert_eq!(
        problems(&def),
        [
            "sector \"Sector A\": has 2 rally points: Square, Market",
            "sector \"Sector B\": has no rally point",
        ]
    );
}

#[test]
fn an_entry_on_a_bridge_is_fine() {
    let def = river()
        .bridge("Bridge", rect(1, 1, 4, 2))
        .entry("On the bridge", at(5.0, 3.0))
        .build();
    assert_eq!(problems(&def), Vec::<String>::new());
}

#[test]
fn every_sector_is_reachable_on_foot() {
    // No bridge: the east bank can't be reached from the west.
    let def = river().entry("West", at(1.0, 1.0)).build();
    assert_eq!(
        problems(&def),
        ["sector \"Sector B\": can't be reached on foot from any entry"]
    );

    // A ford is walkable.
    let def = TestMap::rows(&["..~~..", "..ff..", "..~~.."])
        .sectors(&["AAABBB", "AAABBB", "AAABBB"])
        .entry("West", at(1.0, 1.0))
        .build();
    assert_eq!(problems(&def), Vec::<String>::new());
}

#[test]
fn checks_after_broken_grids_are_skipped() {
    let mut def = river().entry("West", at(1.0, 1.0)).build();
    def.terrain[0] = "..~".into();
    // Only the grid problem: reachability can't be checked without a terrain grid.
    assert_eq!(
        problems(&def),
        ["map: terrain row 0 has 3 cells, expected 6"]
    );
}

#[test]
fn roads() {
    use crate::map::def::RoadDef;
    let road = |name: &str, width, points: &[(f32, f32)]| RoadDef {
        name: name.into(),
        width,
        points: points.iter().map(|&(x, y)| at(x, y)).collect(),
    };
    // 6 × 4 cells of 2 m: 12 × 8 m.
    let mut def = river().bridge("Bridge", rect(1, 1, 4, 2)).build();
    def.roads = vec![road("Lane", 4.0, &[(0.0, 1.0), (6.0, 4.0), (12.0, 8.0)])];
    assert_eq!(problems(&def), Vec::<String>::new());
    def.roads = vec![
        road("Short", 4.0, &[(1.0, 1.0)]),
        road("Thin", 0.0, &[(1.0, 1.0), (2.0, 2.0)]),
        road("Out", 4.0, &[(1.0, 1.0), (13.0, 2.0)]),
    ];
    assert_eq!(
        problems(&def),
        [
            "road \"Short\": has 1 points; a road needs two or more",
            "road \"Thin\": width must be more than 0 m, got 0",
            "road \"Out\": point (13, 2) is outside the map",
        ]
    );
}
