//! Checks of the staging points.

use super::*;

#[test]
fn staging_points_stand_on_lasting_dry_ground() {
    let def = river()
        .bridge("Bridge", rect(1, 1, 4, 2))
        .staging('A', at(5.0, 7.0))
        .staging('B', at(7.0, 3.0))
        .build();
    assert_eq!(
        problems(&def),
        [
            "staging point \"Staging A\": is on water, at tile (2, 3)",
            "staging point \"Staging B\": is on bridge \"Bridge\", at tile (3, 1)",
        ]
    );
    let mut def = TestMap::rows(&["..ff..", "..~~..", "..~~..", "..~~.."])
        .sectors(&["AAABBB", "AAABBB", "AAABBB", "AAABBB"])
        .staging('A', at(5.0, 1.0))
        .staging('B', at(13.0, 1.0))
        .build();
    def.staging_points[0].name = "Ford bank".into();
    def.staging_points.push(StagingPointDef {
        name: String::new(),
        at: at(1.0, 1.0),
    });
    assert_problem(
        &def,
        "staging point \"Ford bank\"",
        "is on a ford, at tile (2, 0)",
    );
    assert_problem(
        &def,
        "staging point \"Staging B\"",
        "at (13, 1) m, outside the map (12 × 8 m)",
    );
    assert_problem(&def, "map", "a staging point has no name");
}

#[test]
fn a_sector_has_at_most_one_staging_point() {
    let mut def = river()
        .bridge("Bridge", rect(1, 1, 4, 2))
        .staging('B', at(9.0, 7.0))
        .staging('B', at(11.0, 5.0))
        .build();
    def.staging_points[0].name = "Yard".into();
    def.staging_points[1].name = "Square".into();
    assert_eq!(
        problems(&def),
        ["sector \"Sector B\": has 2 staging points: Yard, Square"]
    );
    def.staging_points[1].name = "Yard".into();
    assert_problem(&def, "staging point \"Yard\"", "name is used twice");
}

#[test]
fn a_sector_without_a_staging_point_stages_at_its_rally_point() {
    let def = river()
        .bridge("Bridge", rect(1, 1, 4, 2))
        .staging('B', at(9.0, 1.0))
        .build();
    let map = Map::load(&def).unwrap();
    assert_eq!(map.staging_point(SectorId(1)), at(9.0, 1.0));
    assert_eq!(map.staging_point(SectorId(0)), map.rally_point(SectorId(0)));
    assert!(map.staging_points()[0].is_none());
}
