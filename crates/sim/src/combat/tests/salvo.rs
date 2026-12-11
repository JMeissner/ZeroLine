//! A rocket truck: it sets up, fires its salvo's rounds a short interval apart, then reloads
//! before the next salvo, aiming or not.

use super::*;
use crate::core::clock::Tick;

const SECOND: u32 = 20;

/// The ticks a rocket truck at x = 20 m fired at riflemen 140 m away, over `ticks` of
/// `fire` alone (nothing moves, nobody is hurt).
fn salvos(ticks: u32) -> Vec<u32> {
    let mut w = TestWorld::shipped()
        .map(TestMap::open(200, 40))
        .squad(
            "rocket_truck",
            Side::Attacker,
            SquadOrder::Hold,
            &[vec2(20.0, 40.0)],
        )
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &line(160.0, 10),
        )
        .build();
    let rockets = w
        .content
        .unit(w.content.unit_id("rocket_truck").unwrap())
        .weapon
        .0;
    let mut shots = Vec::new();
    for _ in 0..ticks {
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
        for e in w.events.out.drain() {
            if matches!(e, PresentationEvent::Shot { weapon, .. } if weapon == rockets) {
                shots.push(w.clock.0);
            }
        }
        w.events.hits.clear();
        w.events.fired.clear();
        w.events.explosions.clear();
        w.clock = Tick(w.clock.0 + 1);
    }
    shots
}

#[test]
fn a_rocket_truck_fires_its_salvo_then_reloads_before_the_next() {
    let shots = salvos(90 * SECOND);
    let salvo = salvo_rounds();
    assert!(shots.len() > salvo, "{shots:?}");
    // The first salvo: its rounds within a few seconds.
    let first = &shots[..salvo];
    assert!(first[salvo - 1] - first[0] < 8 * SECOND, "{first:?}");
    // Then nothing for most of the 45 s reload (jitter: at least 0.85 of it).
    let gap = shots[salvo] - shots[salvo - 1];
    assert!(gap >= 38 * SECOND, "reloaded in {} s", gap / SECOND);
    assert!(gap <= 53 * SECOND, "reloaded in {} s", gap / SECOND);
}

/// The shipped rockets' rounds per salvo.
fn salvo_rounds() -> usize {
    let content = shipped_content();
    let weapon = content.weapon_of(content.unit_id("rocket_truck").unwrap());
    usize::try_from(weapon.salvo.expect("rockets fire in salvos").rounds).unwrap()
}
