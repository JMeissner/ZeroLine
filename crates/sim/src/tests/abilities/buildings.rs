//! Abilities against what stands on the map: one air strike brings any house down, a house
//! takes a couple of barrages, a barrage clears sandbags and a roadblock, and the walls
//! shield a garrison until the house falls on it. As with the matchups, the numbers encode
//! the intent: when one fails, tune `structureDamage` in `content/abilities.json` (or the
//! hit points), not the test.

use super::*;
use crate::core::events::Build;
use crate::core::grid::{Cell, CellRect};
use crate::core::ids::{DestructibleId, StructureId};
use crate::map::{DestructibleState, GroundKind};
use crate::testing::rect;

const HOUSE: DestructibleId = DestructibleId(0);
/// The middle of the house, north of the road.
const MIDDLE: Vec2 = vec2(100.0, 20.0);

/// `open`, with a house of `w × h` cells (2 m) and `hp` hit points around `MIDDLE`, and a
/// second gun (six barrages are more than one gun holds).
fn with_house(seed: u64, w: u32, h: u32, hp: Scalar) -> TestWorld {
    open(seed)
        .map(
            road()
                .building("House", rect(50 - w / 2, 10 - h / 2, w, h), 12)
                .hp(hp),
        )
        .structure("artillery_gun", crate::forces::Side::Defender, 0, 30)
}

fn standing(w: &World) -> bool {
    w.map.destructible(HOUSE).state != DestructibleState::Destroyed
}

/// How many barrages on `MIDDLE`, one every 70 s, bring the house down (`None`: not 6).
fn barrages_to_fall(seed: u64, w: u32, h: u32, hp: Scalar) -> Option<u32> {
    let mut world = with_house(seed, w, h, hp).build();
    for n in 1..=6 {
        let barrage = cast(&world, "artillery_barrage", point(MIDDLE));
        run(&mut world, 70 * TICKS_PER_SECOND, vec![(0, barrage)]);
        if !standing(&world) {
            return Some(n);
        }
    }
    None
}

#[test]
fn one_air_strike_brings_down_the_biggest_house_along_across_or_beside_it() {
    // The Church: 16 × 12 m, 800 hp.
    let lines = [
        (vec2(50.0, 20.0), vec2(150.0, 20.0)),
        // Diagonally across.
        (vec2(80.0, 0.0), vec2(120.0, 40.0)),
        // 4 m past the north wall.
        (vec2(50.0, 10.0), vec2(150.0, 10.0)),
    ];
    for (from, toward) in lines {
        let mut w = with_house(1, 8, 6, 800.0).build();
        let strike = cast(&w, "air_strike", Target::Line { from, toward });
        run(&mut w, 10 * TICKS_PER_SECOND, vec![(0, strike)]);
        assert!(!standing(&w), "{from:?} → {toward:?}");
    }
}

#[test]
fn a_house_takes_a_couple_of_barrages() {
    // Per seed, the fewest and most barrages; over the seeds, the mean's range. A seed whose
    // shells scatter wide can need a fourth for a big house.
    for (w, h, hp, fewest, most, mean) in [
        // The Town hall: 12 × 12 m, 600 hp.
        (6, 6, 600.0, 2, 4, 2.0..=3.0),
        // The Church.
        (8, 6, 800.0, 2, 4, 2.2..=3.2),
        // The Toll house: 8 × 8 m, 250 hp.
        (4, 4, 250.0, 1, 3, 1.2..=2.2),
    ] {
        let mut total = 0;
        for seed in 1..=SEEDS {
            let n = barrages_to_fall(seed, w, h, hp);
            assert!(
                n.is_some_and(|n| (fewest..=most).contains(&n)),
                "{w} × {h} cells, {hp} hp, seed {seed}: {n:?}"
            );
            total += n.unwrap_or(0);
        }
        #[allow(clippy::cast_precision_loss)] // small counts
        let m = total as f32 / SEEDS as f32;
        assert!(mean.contains(&m), "{w} × {h} cells, {hp} hp: mean {m}");
    }
}

/// Builds `id` for the defender over `area` (cells).
fn build(w: &mut World, id: &str, area: CellRect) -> StructureId {
    let def = w.content.structure_id(id).unwrap();
    w.events.build.push(Build {
        def,
        side: Side::Defender,
        footprint: crate::testing::footprint(&w.content, def, area),
        start: crate::core::events::StructureStart::Placed,
    });
    step(w, &[]);
    w.map.structures().iter().last().map(|(id, _)| id).unwrap()
}

fn cells(x: u32, y: u32, width: u32, height: u32) -> CellRect {
    crate::map::cell_rect(rect(x, y, width, height))
}

#[test]
fn a_barrage_usually_clears_sandbags_and_a_roadblock() {
    for (id, width) in [("sandbags", 4), ("roadblock", 5)] {
        let mut cleared = 0;
        for seed in 1..=SEEDS {
            let mut w = open(seed).build();
            let s = build(&mut w, id, cells(50 - width / 2, 10, width, 1));
            let barrage = cast(&w, "artillery_barrage", point(MIDDLE));
            run(&mut w, 20 * TICKS_PER_SECOND, vec![(0, barrage)]);
            cleared += usize::from(w.map.structure(s).is_none());
        }
        let usually = usize::try_from(SEEDS / 2).unwrap();
        assert!(cleared > usually, "{id}: {cleared} of {SEEDS}");
    }
}

#[test]
fn an_air_strike_clears_what_it_crosses() {
    for (id, width) in [("sandbags", 4), ("roadblock", 5)] {
        let mut w = open(1).build();
        let s = build(&mut w, id, cells(50 - width / 2, 10, width, 1));
        let strike = cast(
            &w,
            "air_strike",
            Target::Line {
                from: vec2(80.0, 0.0),
                toward: vec2(120.0, 40.0),
            },
        );
        run(&mut w, 10 * TICKS_PER_SECOND, vec![(0, strike)]);
        assert_eq!(w.map.structure(s), None, "{id}");
        let ground = w.map.ground().get(Cell { x: 50, y: 10 }).kind();
        assert_eq!(ground, GroundKind::Open, "{id}");
    }
}

#[test]
fn walls_shield_a_garrison_from_a_barrage() {
    let mut garrison = 0;
    let mut open_ground = 0;
    for seed in 1..=SEEDS {
        for housed in [true, false] {
            // A house no barrage brings down, or none at all.
            let base = if housed {
                with_house(seed, 6, 6, 10_000.0)
            } else {
                open(seed)
            };
            let order = if housed {
                SquadOrder::Garrison { building: HOUSE }
            } else {
                SquadOrder::Hold
            };
            let mut w = base
                .squad(
                    "rifle_squad",
                    Side::Attacker,
                    order,
                    &line(MIDDLE.x, MIDDLE.y + 10.0, 10),
                )
                .build();
            // Walk in (or stand still), then the barrage.
            run(&mut w, 20 * TICKS_PER_SECOND, vec![]);
            let inside = w
                .forces
                .agents
                .iter()
                .filter(|(_, a)| w.map.ground_kind_at(a.pos) == Some(GroundKind::Building))
                .count();
            assert_eq!(inside, if housed { 10 } else { 0 }, "seed {seed}");
            let barrage = cast(&w, "artillery_barrage", point(MIDDLE));
            run(&mut w, 20 * TICKS_PER_SECOND, vec![(0, barrage)]);
            let lost = 10 - soldiers(&w, Side::Attacker).first().map_or(0, Vec::len);
            if housed {
                garrison += lost;
            } else {
                open_ground += lost;
            }
        }
    }
    assert!(
        garrison * 4 <= open_ground && open_ground > 0,
        "the garrison lost {garrison}, the squad in the open {open_ground}"
    );
}
