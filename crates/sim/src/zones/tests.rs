use super::*;
use crate::core::ids::SquadId;
use crate::testing::{TestMap, rect, shipped_content};
use slotmap::KeyData;

fn squad(i: u64) -> SquadId {
    SquadId::from(KeyData::from_ffi((1 << 32) | i))
}

fn foot() -> MovementClass {
    shipped_content()
        .class_of(shipped_content().unit_id("rifle_squad").unwrap())
        .clone()
}

#[test]
fn one_squad_gets_the_whole_zone() {
    let area = rect(3, 4, 20, 2);
    assert_eq!(shares(area, &[(squad(1), 10)]), [(squad(1), area)]);
}

#[test]
fn a_rifle_squad_and_an_mg_team_split_ten_to_four_along_the_long_side() {
    // 20 cells: 20 × 10/14 = 14.3 → 14 and 6.
    let s = shares(rect(0, 0, 20, 2), &[(squad(1), 10), (squad(2), 4)]);
    assert_eq!(
        s,
        [(squad(1), rect(0, 0, 14, 2)), (squad(2), rect(14, 0, 6, 2))]
    );
}

#[test]
fn a_tall_zone_splits_top_to_bottom_and_shares_cover_it_in_order() {
    let area = rect(5, 5, 3, 30);
    let holders = [(squad(3), 10), (squad(1), 10), (squad(2), 10)];
    let s = shares(area, &holders);
    assert_eq!(
        s.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
        [squad(3), squad(1), squad(2)]
    );
    let mut y = 5;
    for (_, a) in &s {
        assert_eq!((a.x, a.width), (5, 3));
        assert_eq!(a.y, y, "no gaps");
        assert_eq!(a.height, 10);
        y += a.height;
    }
    assert_eq!(y, 35);
}

#[test]
fn more_holders_than_cells_still_get_a_cell_each() {
    let s = shares(
        rect(0, 0, 2, 2),
        &[(squad(1), 10), (squad(2), 1), (squad(3), 10)],
    );
    assert!(s.iter().all(|(_, a)| a.width >= 1 && a.x + a.width <= 2));
}

#[test]
fn ten_soldiers_in_a_40_by_4_m_strip_stand_in_one_line() {
    let map = Map::load(&TestMap::open(40, 10).build()).unwrap();
    let points = slots(rect(5, 2, 20, 2), 10, 1.6, &map, &foot());
    assert_eq!(points.len(), 10);
    for (i, p) in points.iter().enumerate() {
        assert!((p.y - 6.0).abs() < 1e-4, "{p:?}");
        assert!(p.x > 10.0 && p.x < 50.0, "{p:?}");
        for q in &points[i + 1..] {
            assert!((*p - *q).length() >= 1.6);
        }
    }
    // Ordered along the strip.
    assert!(points.windows(2).all(|w| w[0].x < w[1].x));
}

#[test]
fn slots_stay_on_ground_the_class_can_enter() {
    // Water over the middle of the strip.
    let map = Map::load(&TestMap::rows(&["..........~~~~.........."; 6]).build()).unwrap();
    let class = foot();
    let points = slots(rect(0, 1, 24, 3), 10, 1.6, &map, &class);
    assert_eq!(points.len(), 10);
    for (i, p) in points.iter().enumerate() {
        assert!(class.passable(map.ground_kind_at(*p).unwrap()), "{p:?}");
        for q in &points[i + 1..] {
            assert!((*p - *q).length() >= 1.6, "{p:?} {q:?}");
        }
    }
}

#[test]
fn a_strip_too_small_falls_back_to_the_hex() {
    let map = Map::load(&TestMap::open(30, 30).build()).unwrap();
    // 2 × 2 m for 10 soldiers: hex rings around the middle (11, 11).
    let points = slots(rect(5, 5, 1, 1), 10, 1.6, &map, &foot());
    assert_eq!(points.len(), 10);
    assert_eq!(points[0], vec2(11.0, 11.0));
    for (i, p) in points.iter().enumerate() {
        for q in &points[i + 1..] {
            assert!((*p - *q).length() >= 1.59, "{p:?} {q:?}");
        }
    }
}

#[test]
fn refs_name_live_zones_only() {
    let mut zones = Zones::default();
    let a = zones.insert(Zone {
        side: Side::Defender,
        area: rect(0, 0, 2, 2),
    });
    let r = ZoneRef::of(a);
    assert_eq!(
        r,
        ZoneRef {
            index: 1,
            version: 1
        }
    );
    assert_eq!(zones.find(r), Some(a));
    zones.remove(a);
    assert_eq!(zones.find(r), None);
}
