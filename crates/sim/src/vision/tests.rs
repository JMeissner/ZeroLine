//! Tests of vision through the full tick: refresh timing, hills, map changes.

use super::*;
use crate::core::events::Demolish;
use crate::core::ids::DestructibleId;
use crate::core::math::vec2;
use crate::forces::SquadOrder;
use crate::testing::{TestMap, TestWorld, at, rect, step};
use crate::world::World;

/// A defender at (2, 20), behind a house at x = 16–20 m (out of reach of its blast);
/// open ground east of the house.
fn behind_a_house() -> World {
    let map = TestMap::open(60, 20).building("House", rect(8, 6, 2, 8), 2);
    TestWorld::shipped()
        .map(map)
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &[at(2.0, 20.0)],
        )
        .build()
}

/// Moves the world's only agent to `to` (the roster follows at the end of the next tick).
fn teleport(w: &mut World, to: Vec2) {
    let (_, a) = w.forces.agents.iter_mut().next().unwrap();
    a.pos = to;
    a.prev_pos = to;
    w.rosters.rebuild(&w.forces.agents);
}

/// How many ticks until `sees(side, at)` is `want`, up to `limit`.
fn ticks_until(w: &mut World, at: Vec2, want: bool, limit: u32) -> Option<u32> {
    (0..=limit).find(|_| {
        let seen = w.vision.sees(Side::Defender, at);
        if seen != want {
            step(w, &[]);
        }
        seen == want
    })
}

#[test]
fn the_first_tick_already_has_fog() {
    let w = behind_a_house();
    assert!(w.vision.sees(Side::Defender, at(10.0, 25.0)));
    assert!(
        !w.vision.sees(Side::Defender, at(60.0, 20.0)),
        "behind the house"
    );
    assert!(
        !w.vision.sees(Side::Attacker, at(10.0, 20.0)),
        "nobody else looks"
    );
}

#[test]
fn stepping_out_shows_the_ground_within_a_period_and_stepping_back_hides_it_within_two() {
    let mut w = behind_a_house();
    let far = at(60.0, 20.0);
    teleport(&mut w, at(10.0, 4.0));
    let shown = ticks_until(&mut w, far, true, 20).expect("seen once out of cover");
    assert!(shown <= VISION_PERIOD, "{shown}");
    teleport(&mut w, at(10.0, 20.0));
    let hidden = ticks_until(&mut w, far, false, 20).expect("hidden again");
    assert!(hidden <= 2 * VISION_PERIOD, "{hidden}");
}

#[test]
fn a_hill_extends_sight() {
    // A strip 280 m long; the eye stands at its west end, on a hill or on open ground.
    let hill = format!("{}{}", "^".repeat(4), ".".repeat(136));
    let flat = ".".repeat(140);
    let point = vec2(160.0, 5.0);
    let sees = |row: &str| {
        let w = TestWorld::shipped()
            .map(TestMap::rows(&[row; 5]))
            .squad(
                "rifle_squad",
                Side::Defender,
                SquadOrder::Hold,
                &[at(3.0, 5.0)],
            )
            .build();
        w.vision.sees(Side::Defender, point)
    };
    // Rifle squads see 140 m; ×1.25 on a hill is 175 m.
    assert!(!sees(&flat));
    assert!(sees(&hill));
}

#[test]
fn a_blown_building_stops_blocking_sight() {
    let mut w = behind_a_house();
    let far = at(60.0, 20.0);
    w.events.demolish.push(Demolish {
        target: DestructibleId(0),
    });
    let shown = ticks_until(&mut w, far, true, 20).expect("seen through the rubble");
    assert!(shown <= VISION_PERIOD, "{shown}");
}

#[test]
fn kept_casts_give_the_fog_fresh_casts_give() {
    // Two worlds in step; one forgets every kept cast before each tick.
    let (mut kept, mut fresh) = (behind_a_house(), behind_a_house());
    for tick in 0..40 {
        match tick {
            9 => {
                teleport(&mut kept, at(30.0, 30.0));
                teleport(&mut fresh, at(30.0, 30.0));
            }
            21 => {
                for w in [&mut kept, &mut fresh] {
                    w.events.demolish.push(Demolish {
                        target: DestructibleId(0),
                    });
                }
            }
            _ => {}
        }
        fresh.vision.sightlines = Sightlines::default();
        step(&mut kept, &[]);
        step(&mut fresh, &[]);
        assert_eq!(
            kept.vision.fog(Side::Defender).current,
            fresh.vision.fog(Side::Defender).current,
            "tick {tick}"
        );
    }
    assert!(kept.vision.sightlines.len() > 0);
}

#[test]
fn the_same_world_gives_the_same_fog() {
    let run = || {
        let mut w = behind_a_house();
        teleport(&mut w, at(30.0, 30.0));
        for _ in 0..9 {
            step(&mut w, &[]);
        }
        w.vision.fog(Side::Defender).current.clone()
    };
    let fog = run();
    assert_eq!(fog, run());
    assert!(fog.count() > 100);
}

#[test]
fn a_soldier_seated_on_a_wall_sees_out_of_it_and_not_through_the_house() {
    use crate::behavior::Stance;
    // A house over x = 40–64 m; a soldier seated on its east wall.
    let map = TestMap::open(60, 20).building("House", rect(20, 6, 12, 8), 12);
    let mut w = TestWorld::shipped()
        .map(map)
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Garrison {
                building: DestructibleId(0),
            },
            &[at(63.0, 20.0)],
        )
        .build();
    let id = w.forces.agents.iter().next().unwrap().0;
    let seats = w.map.seats(DestructibleId(0)).to_vec();
    let east = seats
        .iter()
        .position(|c| c.x == 31 && (8..=11).contains(&c.y))
        .unwrap();
    w.behavior.stances.insert_for_test(
        id,
        Stance::Seated {
            building: DestructibleId(0),
            seat: u8::try_from(east).unwrap(),
        },
    );
    crate::testing::refresh(&mut w);
    assert!(w.vision.sees(Side::Defender, at(90.0, 20.0)), "east");
    assert!(!w.vision.sees(Side::Defender, at(20.0, 20.0)), "west");
}

/// 200 × 40 m: a defender at the west edge, a forest at x = 100–180 m with an attacker
/// squad deep in it (140, 20) and a house at x = 184–192 m. The defender has drones.
fn forest(attacker: bool) -> World {
    let rows: Vec<String> = (0..20)
        .map(|_| {
            (0..100)
                .map(|x| if (50..90).contains(&x) { 'T' } else { '.' })
                .collect()
        })
        .collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let map = TestMap::rows(&rows).building("House", rect(92, 6, 4, 8), 4);
    let mut t = TestWorld::shipped()
        .map(map)
        .abilities(Side::Defender, &["recon_drone"], (10, 10.0, 10))
        .structure("drone_station", Side::Defender, 0, 0)
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &[at(4.0, 20.0)],
        );
    if attacker {
        t = t.squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &[at(140.0, 18.0), at(140.0, 22.0)],
        );
    }
    t.build()
}

fn drone(w: &World, at: Vec2) -> crate::orders::Command {
    crate::orders::Command::new(crate::orders::Order::UseAbility {
        ability: w.content.ability_id("recon_drone").unwrap(),
        target: crate::orders::Target::Point { at },
    })
}

#[test]
fn a_reveal_shows_a_squad_in_a_forest_for_its_lifetime() {
    let mut w = forest(true);
    let hidden = at(140.0, 18.0);
    for _ in 0..8 {
        step(&mut w, &[]);
    }
    assert!(!w.vision.sees(Side::Defender, hidden));
    let cast = w.clock.0;
    let c = drone(&w, at(140.0, 20.0));
    let out = step(&mut w, &[c]);
    assert!(
        out.events
            .iter()
            .all(|e| !matches!(e, crate::output::PresentationEvent::CommandRejected { .. })),
        "{out:?}"
    );
    let mut seen = Vec::new();
    for _ in 0..30 * 20 {
        seen.push((w.clock.0 - cast, w.vision.sees(Side::Defender, hidden)));
        step(&mut w, &[]);
    }
    let first = seen.iter().find(|(_, s)| *s).unwrap().0;
    let last = seen.iter().rev().find(|(_, s)| *s).unwrap().0;
    // The reveal comes 4 s after the cast and lasts 20 s, to within a vision period.
    assert!((80..=80 + VISION_PERIOD).contains(&first), "{first}");
    assert!((480..=480 + VISION_PERIOD).contains(&last), "{last}");
    assert!(
        seen.iter()
            .filter(|(t, _)| (first..=last).contains(t))
            .all(|(_, s)| *s)
    );
}

#[test]
fn a_reveal_shows_only_its_own_side_and_sees_into_buildings() {
    let mut w = forest(false);
    let house = at(188.0, 20.0);
    let deep = at(160.0, 30.0);
    assert!(!w.vision.sees(Side::Defender, house));
    let c = drone(&w, at(170.0, 20.0));
    step(&mut w, &[c]);
    for _ in 0..5 * 20 {
        step(&mut w, &[]);
    }
    assert!(w.vision.sees(Side::Defender, house));
    assert!(w.vision.sees(Side::Defender, deep));
    assert_eq!(w.vision.fog(Side::Attacker).current.count(), 0);
}

/// A wood over the whole map; a defender squad in a north–south column 2 m apart from
/// (`x`, 10) south, `n` soldiers.
fn in_a_wood(n: usize) -> World {
    let rows = vec!["T".repeat(60); 60];
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    #[allow(clippy::cast_precision_loss)]
    let column: Vec<Vec2> = (0..n).map(|i| at(30.0, 10.0 + 2.0 * i as Scalar)).collect();
    TestWorld::shipped()
        .map(TestMap::rows(&rows))
        .squad("rifle_squad", Side::Defender, SquadOrder::Hold, &column)
        .build()
}

#[test]
fn in_a_wood_a_squad_sees_out_to_the_short_sight_and_no_farther() {
    let w = in_a_wood(1);
    let sees = |x| w.vision.sees(Side::Defender, at(x, 10.0));
    // 25 m is the shipped short sight; the fog rounds it up to whole 4 m cells.
    assert!(sees(32.0) && sees(50.0) && sees(10.0));
    assert!(!sees(66.0) && !sees(100.0));
}

#[test]
fn in_a_wood_every_soldier_looks_for_himself() {
    // A column 38 m long: its eye is in the middle, 20 m from either end.
    let w = in_a_wood(20);
    let tail = at(30.0, 48.0);
    assert!(w.vision.sees(Side::Defender, tail + vec2(20.0, 10.0)));
    assert!(w.vision.sees(Side::Defender, tail + vec2(-20.0, 10.0)));
}

/// 160 × 40 m: open ground over x = 0–100 m, a wood over 100–160 m. A defender soldier `x`
/// m east, and an attacker soldier at 10 m if `attacker`.
fn at_a_wood(x: Scalar, attacker: bool) -> World {
    let row = format!("{}{}", ".".repeat(50), "T".repeat(30));
    let mut t = TestWorld::shipped()
        .map(TestMap::rows(&vec![row.as_str(); 20]))
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &[at(x, 20.0)],
        );
    if attacker {
        t = t.squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &[at(10.0, 20.0)],
        );
    }
    t.build()
}

#[test]
fn from_the_fringe_of_a_wood_a_soldier_sees_out_and_is_not_seen() {
    // 8 m in: behind the tree line (100–104 m), within the see-out (10 m).
    let w = at_a_wood(108.0, true);
    assert!(w.vision.sees(Side::Defender, at(10.0, 20.0)), "out");
    assert!(
        w.vision.sees(Side::Attacker, at(102.0, 20.0)),
        "the tree line"
    );
    assert!(!w.vision.sees(Side::Attacker, at(108.0, 20.0)), "in");
}

#[test]
fn deeper_than_the_see_out_a_soldier_neither_sees_out_nor_is_seen() {
    let w = at_a_wood(120.0, true);
    assert!(!w.vision.sees(Side::Defender, at(10.0, 20.0)));
    assert!(!w.vision.sees(Side::Attacker, at(120.0, 20.0)));
}

#[test]
fn a_soldier_who_fires_is_seen_by_the_enemy_for_the_muzzle_flash() {
    // Nobody to fire at: the one flash is all there is.
    let mut w = at_a_wood(108.0, false);
    let spot = at(108.0, 20.0);
    let mut fired = EventQueue::default();
    fired.push(crate::core::events::Fired {
        side: Side::Defender,
        at: spot,
    });
    let fired_at = w.clock.0;
    flash(&mut w.vision, &fired, &w.content, w.clock);
    assert!(
        w.vision.flashes(Side::Defender).is_empty(),
        "not his own side"
    );
    let mut seen = Vec::new();
    for _ in 0..5 * 20 {
        step(&mut w, &[]);
        seen.push((w.clock.0 - fired_at, w.vision.sees(Side::Attacker, spot)));
    }
    let first = seen.iter().find(|(_, s)| *s).unwrap().0;
    let last = seen.iter().rev().find(|(_, s)| *s).unwrap().0;
    // 3 s is the shipped muzzle flash.
    assert!(first <= VISION_PERIOD, "{first}");
    assert!((60..=60 + VISION_PERIOD).contains(&last), "{last}");
    assert!(
        seen.iter()
            .filter(|(t, _)| (first..=last).contains(t))
            .all(|(_, s)| *s)
    );
    assert!(w.vision.flashes(Side::Attacker).is_empty(), "forgotten");
}

/// An open field 250 cells (500 m) long, with an observation post for the defender at
/// cells (10, 10)–(11, 11) (its middle at 22 m, 22 m) and nobody on the map.
fn a_tower() -> World {
    TestWorld::shipped()
        .map(TestMap::open(250, 30))
        .structure("observation_post", Side::Defender, 10, 10)
        .build()
}

#[test]
fn an_observation_post_sees_far_on_its_own_and_only_for_its_side() {
    let mut w = a_tower();
    for _ in 0..VISION_PERIOD {
        step(&mut w, &[]);
    }
    // 350 m out from its middle, past any squad's sight; not 400 m out.
    assert!(w.vision.sees(Side::Defender, at(22.0 + 340.0, 22.0)));
    assert!(!w.vision.sees(Side::Defender, at(22.0 + 400.0, 22.0)));
    // Over its own walls, every way round.
    assert!(w.vision.sees(Side::Defender, at(2.0, 22.0)));
    assert!(w.vision.sees(Side::Defender, at(22.0, 2.0)));
    assert!(!w.vision.sees(Side::Attacker, at(60.0, 22.0)));
}

#[test]
fn an_observation_post_worn_down_sees_no_more() {
    use crate::core::events::{Blast, BlastArea, Explosion};
    let mut w = a_tower();
    w.events.explosions.push(Explosion {
        area: BlastArea::Circle {
            at: at(22.0, 22.0),
            radius: 3.0,
        },
        damage: 0.0,
        suppression: 0.0,
        structure_damage: 500.0,
        from: Blast::Demolition,
    });
    crate::map::demolish(
        &mut w.map,
        &w.content,
        &crate::core::events::EventQueue::default(),
        &mut w.events.map_changed,
        &mut w.events.explosions,
        &mut w.events.collapses,
        &mut w.events.out,
    );
    assert_eq!(w.map.structures().len(), 0);
    for _ in 0..2 * VISION_PERIOD {
        step(&mut w, &[]);
    }
    assert!(!w.vision.sees(Side::Defender, at(200.0, 22.0)));
}
