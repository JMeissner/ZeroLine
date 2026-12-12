//! The runner, one rule each, on hand-built stores.

use super::*;
use crate::content::{AbilityDef, AbilityLook, ImpactPlace, StepDef, TargetDef};
use crate::core::math::vec2;
use crate::orders::Target;
use crate::testing::TestWorld;
use crate::world::World;

const SECOND: u32 = 20;

/// Every blast of `ticks` ticks of the runner and the flight of its aircraft (`air::fly`,
/// as in the tick), from tick 0, with `casts` cast at tick 0. Returns `(tick, blast)`.
fn play(w: &mut World, casts: &[Cast], ticks: u32) -> Vec<(u32, Explosion)> {
    let mut blasts = Vec::new();
    for t in 0..ticks {
        let mut queue = EventQueue::default();
        if t == 0 {
            for &c in casts {
                queue.push(c);
            }
        }
        let mut explosions = EventQueue::default();
        let mut out = EventQueue::default();
        let mut launches = EventQueue::default();
        run(
            &mut w.abilities,
            &mut w.effects,
            &w.content,
            w.map.structures(),
            &w.air,
            &crate::abilities::Sighting {
                forces: &w.forces,
                vision: &w.vision,
                content: &w.content,
            },
            w.territory.momentum(),
            Tick(t),
            &queue,
            &mut w.rng,
            &mut launches,
            &mut explosions,
            &mut out,
        );
        crate::air::fly(
            &mut w.air,
            &w.abilities,
            &w.content,
            &w.forces.agents,
            w.map.bounds(),
            Tick(t),
            &launches,
            &mut crate::air::FlyOut {
                rng: &mut w.rng,
                explosions: &mut explosions,
                air_hits: &mut EventQueue::default(),
                out: &mut out,
            },
        );
        blasts.extend(explosions.drain().map(|e| (t, e)));
    }
    blasts
}

fn id(w: &World, ability: &str) -> AbilityDefId {
    w.content.ability_id(ability).unwrap()
}

fn cast(w: &World, ability: &str, side: Side, target: Target) -> Cast {
    Cast {
        side,
        ability: id(w, ability),
        target,
        reload: Reload::Side,
        origin: Origin::Overhead,
    }
}

fn sighting(w: &World) -> Sighting<'_> {
    Sighting {
        forces: &w.forces,
        vision: &w.vision,
        content: &w.content,
    }
}

fn point(x: f32, y: f32) -> Target {
    Target::Point { at: vec2(x, y) }
}

#[test]
#[allow(clippy::float_cmp)] // the content's values, copied
fn the_first_impact_comes_after_the_warning_then_one_every_interval() {
    let mut w = TestWorld::new().build();
    let barrage = cast(&w, "artillery_barrage", Side::Defender, point(25.0, 25.0));
    let blasts = play(&mut w, &[barrage], 20 * SECOND);
    let ticks: Vec<u32> = blasts.iter().map(|(t, _)| *t).collect();
    // 16 shells, 0.4 s apart.
    let expected: Vec<u32> = (0..16).map(|i| 8 * SECOND + i * 8).collect();
    assert_eq!(ticks, expected);
    assert!(
        blasts
            .iter()
            .all(|(_, e)| e.area.circle().1 == 8.0 && e.damage == 50.0 && e.suppression == 0.8)
    );
}

#[test]
fn scattered_impacts_land_inside_the_target_disc() {
    for seed in 1..=200 {
        let mut w = TestWorld::new().seed(seed).build();
        let barrage = cast(&w, "artillery_barrage", Side::Defender, point(20.0, 30.0));
        let blasts = play(&mut w, &[barrage], 15 * SECOND);
        assert_eq!(blasts.len(), 16);
        for (_, e) in blasts {
            assert!(
                (e.area.circle().0 - vec2(20.0, 30.0)).length() <= 25.0 + 1e-3,
                "{e:?}"
            );
        }
    }
}

#[test]
fn along_impacts_are_evenly_spaced_on_the_line() {
    let mut w = TestWorld::new().build();
    let from = vec2(10.0, 10.0);
    let strike = cast(
        &w,
        "air_strike",
        Side::Defender,
        Target::Line {
            from,
            toward: vec2(13.0, 14.0),
        },
    );
    let blasts = play(&mut w, &[strike], 10 * SECOND);
    assert_eq!(blasts.len(), 16);
    let dir = vec2(0.6, 0.8);
    for (i, (_, e)) in blasts.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let expected = from + dir * (100.0 * (i as f32 + 0.5) / 16.0);
        assert!((e.area.circle().0 - expected).length() < 1e-3, "{i}: {e:?}");
    }
}

#[test]
fn a_reveal_creates_one_effect_that_ends_on_time() {
    let mut w = TestWorld::new().build();
    let drone = cast(&w, "recon_drone", Side::Attacker, point(5.0, 6.0));
    play(&mut w, &[drone], 4 * SECOND + 1);
    let effects: Vec<Effect> = w.effects.iter().map(|(_, e)| *e).collect();
    // The drone that carries it is the one in the air.
    let (drone_id, _) = w.air.iter().next().expect("the drone flies");
    assert_eq!(
        effects,
        [Effect {
            side: Side::Attacker,
            kind: EffectKind::Reveal {
                at: vec2(5.0, 6.0),
                radius: 100.0
            },
            ends_at: Tick(24 * SECOND),
            source: crate::abilities::EffectSource::Carried(drone_id),
        }]
    );
    // The strike is done with its one beat.
    assert_eq!(w.abilities.strikes().count(), 0);
    let mut later = |t: u32| {
        run(
            &mut w.abilities,
            &mut w.effects,
            &w.content,
            w.map.structures(),
            &w.air,
            &crate::abilities::Sighting {
                forces: &w.forces,
                vision: &w.vision,
                content: &w.content,
            },
            0.0,
            Tick(t),
            &EventQueue::default(),
            &mut w.rng,
            &mut EventQueue::default(),
            &mut EventQueue::default(),
            &mut EventQueue::default(),
        );
        w.effects.len()
    };
    assert_eq!(later(24 * SECOND - 1), 1);
    assert_eq!(later(24 * SECOND), 0);
}

#[test]
fn a_strike_is_removed_after_its_last_beat() {
    let mut w = TestWorld::new().build();
    let barrage = cast(&w, "artillery_barrage", Side::Defender, point(25.0, 25.0));
    let last = 8 * SECOND + 15 * 8;
    play(&mut w, &[barrage], last);
    assert_eq!(w.abilities.strikes().count(), 1);
    let (_, s) = w.abilities.strikes().next().unwrap();
    assert_eq!(usize::from(s.next), 15);
    let mut out = EventQueue::default();
    run(
        &mut w.abilities,
        &mut w.effects,
        &w.content,
        w.map.structures(),
        &w.air,
        &crate::abilities::Sighting {
            forces: &w.forces,
            vision: &w.vision,
            content: &w.content,
        },
        0.0,
        Tick(last),
        &EventQueue::default(),
        &mut w.rng,
        &mut EventQueue::default(),
        &mut EventQueue::default(),
        &mut out,
    );
    assert_eq!(w.abilities.strikes().count(), 0);
}

#[test]
fn the_cooldown_is_set_at_the_cast_and_momentum_shortens_the_attackers() {
    let mut w = TestWorld::new().build();
    let barrage = id(&w, "artillery_barrage");
    let mut out = EventQueue::default();
    let mut casts = EventQueue::default();
    casts.push(cast(
        &w,
        "artillery_barrage",
        Side::Defender,
        point(5.0, 5.0),
    ));
    casts.push(cast(
        &w,
        "artillery_barrage",
        Side::Attacker,
        point(9.0, 5.0),
    ));
    run(
        &mut w.abilities,
        &mut w.effects,
        &w.content,
        w.map.structures(),
        &w.air,
        &crate::abilities::Sighting {
            forces: &w.forces,
            vision: &w.vision,
            content: &w.content,
        },
        1.0,
        Tick(100),
        &casts,
        &mut w.rng,
        &mut EventQueue::default(),
        &mut EventQueue::default(),
        &mut out,
    );
    assert_eq!(
        w.abilities.ready_at(Side::Defender, barrage),
        Tick(100 + 65 * SECOND)
    );
    assert_eq!(
        w.abilities.ready_at(Side::Attacker, barrage),
        Tick(100 + 65 * SECOND / 2)
    );
    assert_eq!(
        w.abilities.ready_in(Side::Defender, barrage, Tick(110)),
        Duration(65 * SECOND - 10)
    );
    let called: Vec<PresentationEvent> = out.drain().collect();
    assert_eq!(
        called[0],
        PresentationEvent::StrikeCalled {
            side: Side::Defender,
            ability: barrage.0,
            at: vec2(5.0, 5.0)
        }
    );
    assert_eq!(called.len(), 2);
}

/// A test ability: one impact at the target's center after `delay` s.
fn shell(delay: f32) -> AbilityDef {
    AbilityDef {
        id: "shell".into(),
        name: "Shell".into(),
        cost: 1,
        cooldown: 5.0,
        target: TargetDef::Area { radius: 5.0 },
        look: AbilityLook::Shells,
        assets: None,
        approach: crate::content::ApproachDef::None,
        carrier: None,
        steps: vec![
            StepDef::Delay { seconds: delay },
            StepDef::Impact {
                place: ImpactPlace::Center,
                only: crate::content::Quarry::Any,
                spread: 0.0,
                radius: 3.0,
                damage: 10.0,
                suppression: 0.5,
                structure_damage: 0.0,
            },
        ],
    }
}

#[test]
fn a_delay_of_zero_hits_in_the_tick_of_the_cast() {
    let mut w = TestWorld::new()
        .tune(|c| c.abilities.push(shell(0.0)))
        .build();
    let c = cast(&w, "shell", Side::Defender, point(7.0, 8.0));
    let blasts = play(&mut w, &[c], 3);
    assert_eq!(blasts.len(), 1);
    assert_eq!(blasts[0].0, 0);
    assert_eq!(blasts[0].1.area.circle().0, vec2(7.0, 8.0));
    assert_eq!(w.abilities.strikes().count(), 0);
}

#[test]
fn the_same_seed_gives_the_same_impacts() {
    let impacts = |seed| {
        let mut w = TestWorld::new().seed(seed).build();
        let barrage = cast(&w, "artillery_barrage", Side::Defender, point(25.0, 25.0));
        play(&mut w, &[barrage], 15 * SECOND)
    };
    assert_eq!(impacts(5), impacts(5));
    assert_ne!(impacts(5), impacts(6));
}

#[test]
fn an_impact_point_is_a_function_of_the_strike_and_its_beat() {
    let w = TestWorld::new().build();
    let seen = sighting(&w);
    let ability = w.content.ability(id(&w, "artillery_barrage"));
    let strike = |seed| Strike {
        ability: id(&w, "artillery_barrage"),
        side: Side::Defender,
        target: point(25.0, 25.0),
        origin: Origin::Overhead,
        cast: Tick(0),
        next: 0,
        seed,
        dive: crate::abilities::Dive::Pending,
    };
    let at = |s: Strike, beat| s.impact_point(ability, beat, &seen);
    assert_eq!(at(strike(7), 3), at(strike(7), 3));
    assert_ne!(at(strike(7), 3), at(strike(7), 4));
    assert_ne!(at(strike(7), 3), at(strike(8), 3));
    // `impacts_between` lists the same points, at the beats' ticks.
    let s = strike(7);
    let all: Vec<Impact> = s
        .impacts_between(ability, Tick(0), Tick(100 * SECOND), &seen)
        .collect();
    assert_ne!(all.len(), 0);
    for impact in &all {
        let b = ability.timeline[usize::from(impact.beat)];
        assert_eq!(impact.tick, s.cast + b.at);
        assert_eq!(impact.at, s.impact_point(ability, impact.beat, &seen));
    }
    // A window takes the impacts after its start, up to its end.
    let first = all[0].tick;
    assert_eq!(s.impacts_between(ability, first, first, &seen).count(), 0);
    assert_eq!(
        s.impacts_between(ability, Tick(first.0 - 1), first, &seen)
            .count(),
        1
    );
}

#[test]
fn an_asset_reloads_and_counts_its_shots_and_is_forgotten_when_gone() {
    let mut w = TestWorld::new().build();
    crate::testing::place(&mut w, "artillery_gun", Side::Attacker, 0, 0);
    let (gun, _) = w.map.structures().iter().next().unwrap();
    let mut barrage = cast(&w, "artillery_barrage", Side::Attacker, point(25.0, 25.0));
    barrage.reload = Reload::Asset(gun);
    let mut casts = EventQueue::default();
    casts.push(barrage);
    let tick = |w: &mut World, t: u32, momentum: Scalar, casts: &EventQueue<Cast>| {
        run(
            &mut w.abilities,
            &mut w.effects,
            &w.content,
            w.map.structures(),
            &w.air,
            &crate::abilities::Sighting {
                forces: &w.forces,
                vision: &w.vision,
                content: &w.content,
            },
            momentum,
            Tick(t),
            casts,
            &mut w.rng,
            &mut EventQueue::default(),
            &mut EventQueue::default(),
            &mut EventQueue::default(),
        );
    };
    tick(&mut w, 10, 0.0, &casts);
    assert_eq!(
        w.abilities
            .asset(gun, w.content.ability_id("artillery_barrage").unwrap()),
        AssetUse {
            ready_at: Tick(10 + 65 * SECOND),
            fired: 1
        }
    );
    // The side's own cooldown is untouched; the attacker's momentum shortens the reload.
    let ability = id(&w, "artillery_barrage");
    assert_eq!(w.abilities.ready_at(Side::Attacker, ability), Tick(0));
    tick(&mut w, 2000, 1.0, &casts);
    assert_eq!(
        w.abilities
            .asset(gun, w.content.ability_id("artillery_barrage").unwrap()),
        AssetUse {
            ready_at: Tick(2000 + 65 * SECOND / 2),
            fired: 2
        }
    );
    let mut clears = EventQueue::default();
    clears.push(crate::core::events::Clear { structure: gun });
    crate::map::build(
        &mut w.map,
        &w.content,
        &EventQueue::default(),
        &clears,
        &EventQueue::default(),
        &EventQueue::default(),
        &mut EventQueue::default(),
    );
    tick(&mut w, 2001, 0.0, &EventQueue::default());
    assert_eq!(w.abilities.asset_uses().count(), 0);
}

#[test]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a flight of seconds
#[allow(clippy::cast_precision_loss)]
fn a_planes_beats_count_from_its_arrival() {
    let w = TestWorld::new().build();
    let air = id(&w, "air_strike");
    let ability = w.content.ability(air);
    let crate::content::ApproachDef::AirEntry { speed } = ability.approach else {
        panic!("the air strike flies in");
    };
    let strike = Strike {
        ability: air,
        side: Side::Defender,
        target: Target::Line {
            from: vec2(240.0, 0.0),
            toward: vec2(250.0, 0.0),
        },
        origin: Origin::From { at: vec2(0.0, 0.0) },
        cast: Tick(100),
        next: 0,
        seed: 1,
        dive: crate::abilities::Dive::Pending,
    };
    let flight = (240.0 / speed * SECOND as f32).ceil() as u32;
    assert_eq!(strike.start(ability), Tick(100 + flight));
    let first = strike
        .impacts_between(ability, Tick(0), Tick(10_000), &sighting(&w))
        .next()
        .unwrap();
    assert_eq!(first.tick, Tick(100 + flight + ability.warning().0));
    assert_eq!(
        strike.until_first(ability, Tick(100)),
        Duration(flight + ability.warning().0)
    );
    // From overhead it starts at the cast.
    let overhead = Strike {
        origin: Origin::Overhead,
        ..strike
    };
    assert_eq!(overhead.start(ability), Tick(100));
    assert_eq!(overhead.flight_path(ability), None);
}
