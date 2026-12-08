//! An AT gun: it fires only within its traverse, and its shield covers it from the front.

use super::*;
use crate::core::clock::Tick;

/// An AT gun at (20, 80) m facing east (+x, heading 0) on an open map 300 × 160 m, and an
/// enemy `unit` squad at `enemy`.
fn world(unit: &str, enemy: &[Vec2]) -> World {
    TestWorld::shipped()
        .map(TestMap::open(150, 80))
        .squad(
            "at_gun",
            Side::Defender,
            SquadOrder::Hold,
            &[vec2(20.0, 80.0)],
        )
        .squad(unit, Side::Attacker, SquadOrder::Hold, enemy)
        .build()
}

/// `ticks` ticks of `fire` alone; the hits it gave.
fn fire_for(w: &mut World, ticks: u32) -> Vec<Hit> {
    let mut hits = Vec::new();
    for _ in 0..ticks {
        hits.extend(fire_once(w).0);
        w.clock = Tick(w.clock.0 + 1);
    }
    hits
}

#[test]
fn an_at_gun_fires_only_within_its_traverse() {
    let mut ahead = world("tank", &[vec2(150.0, 90.0)]);
    let hits = fire_for(&mut ahead, 20 * 10);
    let tank = squad_of(&ahead, Side::Attacker, "tank");
    assert_eq!(candidates(&ahead, Side::Defender, "at_gun"), [tank]);
    assert!(!hits.is_empty(), "no shot at a tank ahead in 10 s");

    // As far off, but to its side (south).
    let mut aside = world("tank", &[vec2(30.0, 150.0)]);
    assert!(aside.vision.sees(Side::Defender, vec2(30.0, 150.0)));
    fire_once(&mut aside);
    assert_eq!(candidates(&aside, Side::Defender, "at_gun"), []);
    let gun = aside
        .forces
        .agents
        .iter()
        .find(|(_, a)| a.pos == vec2(20.0, 80.0))
        .map(|(id, _)| id)
        .unwrap();
    let shots_by_gun = fire_for(&mut aside, 20 * 10)
        .iter()
        .filter(|h| h.target != gun)
        .count();
    assert_eq!(shots_by_gun, 0);
}

#[test]
fn an_at_guns_shield_covers_it_from_the_front_not_the_flank() {
    // Ten riflemen 60 m off, in front of it and then at its side.
    let front: Vec<Vec2> = (0..10u8)
        .map(|i| vec2(80.0, 62.0 + f32::from(i) * 4.0))
        .collect();
    let flank: Vec<Vec2> = (0..10u8)
        .map(|i| vec2(2.0 + f32::from(i) * 4.0, 140.0))
        .collect();
    let rate = |enemy: &[Vec2]| {
        let mut w = world("rifle_squad", enemy);
        let gun = w
            .forces
            .agents
            .iter()
            .find(|(_, a)| a.pos == vec2(20.0, 80.0))
            .map(|(id, _)| id)
            .unwrap();
        let at_gun: Vec<Hit> = fire_for(&mut w, 20 * 60)
            .into_iter()
            .filter(|h| h.target == gun)
            .collect();
        assert!(at_gun.len() > 100, "{} shots", at_gun.len());
        let hits = at_gun.iter().filter(|h| h.damage > 0.0).count();
        #[allow(clippy::cast_precision_loss)]
        let rate = hits as f32 / at_gun.len() as f32;
        (rate, at_gun[0].suppression)
    };
    let (front_rate, front_suppression) = rate(&front);
    let (flank_rate, flank_suppression) = rate(&flank);
    assert!(
        front_rate < 0.6 * flank_rate,
        "front {front_rate}, flank {flank_rate}"
    );
    assert!(front_suppression < flank_suppression);
}
