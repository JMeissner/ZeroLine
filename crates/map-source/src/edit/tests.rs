#![allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // sizes in whole cells

use super::*;
use crate::style::shipped;
use crate::{compile, parse, report};

fn small() -> MapSource {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/maps/small.map.json");
    parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[track_caller]
fn clean(s: &MapSource) -> crate::Compiled {
    let c = compile(s, &shipped()).unwrap_or_else(|p| panic!("{}", report("t", &p)));
    let errors: Vec<String> = c
        .problems
        .iter()
        .filter(|p| p.is_error())
        .map(ToString::to_string)
        .collect();
    assert_eq!(errors, Vec::<String>::new());
    c
}

#[test]
fn growing_each_edge_keeps_the_sectors_covering_the_map() {
    for e in [
        Edges {
            left: 20.0,
            ..Edges::default()
        },
        Edges {
            top: 20.0,
            ..Edges::default()
        },
        Edges {
            right: 20.0,
            ..Edges::default()
        },
        Edges {
            bottom: 20.0,
            ..Edges::default()
        },
    ] {
        let (s, report) = resize(&small(), e).unwrap();
        assert_eq!(report, ResizeReport::default(), "{e:?}");
        let c = clean(&s);
        assert_eq!(c.def.width, 40 + (e.left + e.right) as u32 / 2);
        assert_eq!(c.def.height, 24 + (e.top + e.bottom) as u32 / 2);
    }
}

#[test]
fn growing_moves_everything_and_keeps_entries_at_the_edge() {
    let (s, _) = resize(
        &small(),
        Edges {
            left: 10.0,
            top: 4.0,
            right: 6.0,
            bottom: 0.0,
        },
    )
    .unwrap();
    assert_eq!(s.buildings[0].rect, [20.0, 14.0, 6.0, 6.0]);
    let entry = s.points.iter().find(|p| p.name == "East road").unwrap();
    assert_eq!(
        entry.at,
        [78.0 + 10.0 + 6.0, 28.0],
        "as near the new east edge"
    );
    assert_eq!(
        s.sectors[0].points[0],
        [0.0, 0.0],
        "the west sector reaches the new corner"
    );
}

#[test]
fn cropping_clips_and_reports() {
    let (s, report) = resize(
        &small(),
        Edges {
            right: -40.0,
            ..Edges::default()
        },
    )
    .unwrap();
    assert_eq!(s.size.width, 40.0);
    assert!(
        report
            .removed
            .contains(&"buildings › \"Barn\" (b2)".to_owned()),
        "{report:?}"
    );
    assert!(
        report
            .removed
            .contains(&"sectors › \"East\" (s2)".to_owned()),
        "{report:?}"
    );
    let entry = s.points.iter().find(|p| p.name == "East road").unwrap();
    assert_eq!(entry.at, [38.0, 24.0], "the entry follows its edge in");
    assert!(
        s.areas
            .iter()
            .all(|a| a.points.iter().all(|p| p[0] <= 40.0))
    );
}

#[test]
fn grown_then_cropped_back_gives_the_same_grid() {
    let original = clean(&small());
    let (grown, _) = resize(
        &small(),
        Edges {
            left: 10.0,
            top: 6.0,
            right: 8.0,
            bottom: 4.0,
        },
    )
    .unwrap();
    let (back, _) = resize(
        &grown,
        Edges {
            left: -10.0,
            top: -6.0,
            right: -8.0,
            bottom: -4.0,
        },
    )
    .unwrap();
    let again = clean(&back);
    assert_eq!(again.def.terrain, original.def.terrain);
    assert_eq!(again.def.sector_grid, original.def.sector_grid);
}

#[test]
fn sizes_off_the_grid_or_too_small_are_refused() {
    assert!(
        resize(
            &small(),
            Edges {
                left: 3.0,
                ..Edges::default()
            }
        )
        .is_err()
    );
    assert!(
        resize(
            &small(),
            Edges {
                right: -76.0,
                ..Edges::default()
            }
        )
        .is_err()
    );
}

#[test]
fn a_ring_clipped_to_a_rectangle() {
    let ring = [[-5.0, -5.0], [5.0, -5.0], [5.0, 5.0], [-5.0, 5.0]];
    assert_eq!(
        clip(&ring, [0.0, 0.0, 10.0, 10.0]),
        [[0.0, 0.0], [5.0, 0.0], [5.0, 5.0], [0.0, 5.0]]
    );
}
