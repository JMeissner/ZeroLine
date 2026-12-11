//! A mortar team: one tube served by three, lobbing a shell over cover at what its side sees,
//! never inside its minimum range, near its own side or on the move.

use super::*;
use crate::core::clock::{Duration, Tick};
use crate::testing::refresh;

/// What a run of `fire` alone gave: the mortar's shots (tick, from, to), the shells that
/// burst (tick, where) and whether any hit came from the mortar itself.
#[derive(Default)]
struct Run {
    shots: Vec<(u32, Vec2, Vec2)>,
    bursts: Vec<(u32, Vec2)>,
    mortar_hits: usize,
}

/// `ticks` ticks of `fire` only (nothing moves, nobody is hurt), `each` before every one.
fn lob_for(w: &mut World, ticks: u32, each: impl Fn(&mut World)) -> Run {
    let mortar = w
        .content
        .unit(w.content.unit_id("mortar_team").unwrap())
        .weapon
        .0;
    let mut run = Run::default();
    for _ in 0..ticks {
        each(w);
        fire(
            &mut w.combat,
            &w.forces,
            &w.rosters,
            &w.map,
            &w.vision,
            &w.air,
            &w.content,
            w.clock,
            &mut w.rng,
            &mut w.events.hits,
            &mut w.events.air_hits,
            &mut w.events.fired,
            &mut w.events.explosions,
            &mut w.events.out,
        );
        for e in w.events.explosions.drain() {
            if e.from
                == (Blast::Weapon {
                    weapon: mortar,
                    side: Side::Defender,
                })
            {
                run.bursts.push((w.clock.0, e.area.circle().0));
            }
        }
        run.mortar_hits += w
            .events
            .hits
            .drain()
            .filter(|h| matches!(h.source, Cause::Weapon { weapon } if weapon == mortar))
            .count();
        for e in w.events.out.drain() {
            if let PresentationEvent::Shot {
                from, to, weapon, ..
            } = e
                && weapon == mortar
            {
                run.shots.push((w.clock.0, from, to));
            }
        }
        w.events.fired.clear();
        w.clock = Tick(w.clock.0 + 1);
    }
    run
}

/// A mortar team at x = 20 m and enemy riflemen at `enemy` m, on an open map 400 m wide.
fn world(enemy: f32) -> TestWorld {
    TestWorld::shipped()
        .map(TestMap::open(200, 40))
        .squad(
            "mortar_team",
            Side::Defender,
            SquadOrder::Hold,
            &line(20.0, 3),
        )
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &line(enemy, 10),
        )
}

#[test]
fn a_mortar_fires_over_a_house_at_what_another_squad_sees() {
    // The riflemen at 160 m are past the team's 120 m sight, behind a house; riflemen of its
    // own at 110 m see them.
    let house = |spotter: bool| {
        let mut b = TestWorld::shipped()
            .map(TestMap::open(200, 40).building("House", rect(30, 5, 5, 30), 10))
            .squad(
                "mortar_team",
                Side::Defender,
                SquadOrder::Hold,
                &line(20.0, 3),
            )
            .squad(
                "rifle_squad",
                Side::Attacker,
                SquadOrder::Hold,
                &line(160.0, 10),
            );
        if spotter {
            b = b.squad(
                "rifle_squad",
                Side::Defender,
                SquadOrder::Hold,
                &line(110.0, 10),
            );
        }
        b.build()
    };
    let mut alone = house(false);
    assert_eq!(lob_for(&mut alone, 20 * 15, |_| {}).shots.len(), 0);
    let mut spotted = house(true);
    let run = lob_for(&mut spotted, 20 * 20, |_| {});
    assert!(!run.shots.is_empty(), "no shell in 20 s");
    assert!(!run.bursts.is_empty(), "no shell landed in 20 s");
    assert_eq!(run.mortar_hits, 0, "a shell hurts only where it lands");
}

#[test]
fn a_shell_lands_where_it_was_aimed_after_its_flight() {
    let mut w = world(130.0).build();
    let run = lob_for(&mut w, 20 * 25, |_| {});
    let flight = Duration::from_seconds(4.0).0;
    assert!(run.shots.len() >= 2, "{} shots", run.shots.len());
    for &(tick, _, to) in &run.shots {
        if tick + flight < w.clock.0 {
            assert!(
                run.bursts.contains(&(tick + flight, to)),
                "the shell of {tick} didn't burst at {to:?} at {}",
                tick + flight
            );
        }
    }
}

#[test]
fn only_the_gunner_fires_and_the_next_one_takes_over_slower() {
    let mut w = world(130.0).build();
    let run = lob_for(&mut w, 20 * 50, |_| {});
    let gunner = line(20.0, 3)[0];
    assert!(run.shots.len() >= 5, "{} shots", run.shots.len());
    assert!(run.shots.iter().all(|&(_, from, _)| from == gunner));
    let gaps = |run: &Run| -> Vec<u32> { run.shots.windows(2).map(|p| p[1].0 - p[0].0).collect() };
    // 8 s apart, give or take the jitter.
    assert!(
        gaps(&run).iter().all(|&g| (136..=184).contains(&g)),
        "{:?}",
        gaps(&run)
    );

    let first = w
        .rosters
        .get(squad_of(&w, Side::Defender, "mortar_team"))
        .unwrap()
        .members[0];
    w.forces.agents.remove(first);
    refresh(&mut w);
    let run = lob_for(&mut w, 20 * 60, |_| {});
    assert!(run.shots.len() >= 3, "{} shots", run.shots.len());
    assert!(
        run.shots
            .iter()
            .all(|&(_, from, _)| from == line(20.0, 3)[1])
    );
    // Two of three hands left: 1.5 × as long between shells.
    assert!(
        gaps(&run).iter().all(|&g| (204..=276).contains(&g)),
        "{:?}",
        gaps(&run)
    );
}

#[test]
fn a_mortar_holds_fire_inside_its_minimum_range() {
    let mut w = world(50.0).build();
    let run = lob_for(&mut w, 20 * 10, |_| {});
    assert_eq!(run.shots.len(), 0);
    assert_eq!(candidates(&w, Side::Defender, "mortar_team"), []);
}

#[test]
fn a_mortar_holds_fire_on_a_squad_its_own_side_is_close_to() {
    let mut w = world(130.0)
        .squad("mg_team", Side::Defender, SquadOrder::Hold, &line(122.0, 4))
        .build();
    assert_eq!(lob_for(&mut w, 20 * 10, |_| {}).shots.len(), 0);
    assert_eq!(candidates(&w, Side::Defender, "mortar_team"), []);
}

#[test]
fn a_mortar_holds_fire_on_the_move() {
    let mut w = world(130.0).build();
    let squad = squad_of(&w, Side::Defender, "mortar_team");
    let walk = |w: &mut World| {
        for (_, a) in w.forces.agents.iter_mut() {
            if a.squad == squad {
                a.desired = vec2(1.0, 0.0);
            }
        }
    };
    assert_eq!(lob_for(&mut w, 20 * 10, walk).shots.len(), 0);
    // Set down, it fires.
    let still = |w: &mut World| {
        for (_, a) in w.forces.agents.iter_mut() {
            a.desired = Vec2::ZERO;
        }
    };
    assert_ne!(lob_for(&mut w, 20 * 15, still).shots.len(), 0);
}

#[test]
fn a_mortar_is_set_up_before_its_first_shell_and_packed_up_to_move() {
    let mut w = world(130.0).build();
    let gunner = w
        .rosters
        .get(squad_of(&w, Side::Defender, "mortar_team"))
        .unwrap()
        .members[0];
    let set_up = Duration::from_seconds(8.0).0;
    // Setting up: no shell yet, and it's ready 8 s after it stood still.
    assert_eq!(lob_for(&mut w, set_up, |_| {}).shots.len(), 0);
    assert_eq!(w.combat.mount(gunner), Some(Tick(set_up)));
    // Set up, it aims (3 s) and fires.
    let first = lob_for(&mut w, 20 * 4, |_| {});
    assert_eq!(first.shots.len(), 1);
    assert!(first.shots[0].0 >= set_up + Duration::from_seconds(3.0).0);
    // Only the gunner sets one up.
    let others = &w
        .rosters
        .get(squad_of(&w, Side::Defender, "mortar_team"))
        .unwrap()
        .members[1..];
    assert!(others.iter().all(|&m| w.combat.mount(m).is_none()));
    // Moving packs it up.
    lob_for(&mut w, 1, move |w: &mut World| {
        w.forces.agents.get_mut(gunner).unwrap().desired = vec2(1.0, 0.0);
    });
    assert_eq!(w.combat.mount(gunner), None);
}
