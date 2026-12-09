use super::*;
use crate::behavior::{Stance, Stances};
use crate::core::events::{Blast, Cause};
use crate::core::ids::{AgentId, DestructibleId};
use crate::core::math::{Vec2, vec2};
use crate::forces::{Side, SquadOrder};
use crate::testing::{TestMap, TestWorld, at, rect};
use crate::world::World;
use proptest::prelude::*;

/// The second squad's nerve.
const BRAVE: Scalar = 2.0;

/// Three squads of four soldiers: two defenders 20 m apart, an attacker 30 m from the first;
/// a fourth, a defender 100 m away. The second defender has nerve 2. Support is off (its
/// own tests are below).
fn world() -> World {
    let four =
        |x: f32, y: f32| -> Vec<Vec2> { (0u8..4).map(|i| vec2(x + f32::from(i), y)).collect() };
    TestWorld::new()
        .map(TestMap::open(80, 40).building("House", rect(60, 30, 4, 4), 8))
        .tune(|c| {
            let mut brave = c.units[0].clone();
            brave.id = "brave".into();
            brave.name = "Brave".into();
            brave.nerve = BRAVE;
            c.units.push(brave);
            c.behavior.morale.support.steady = 1.0;
            c.behavior.morale.support.outnumbered = 1.0;
        })
        .squad(
            "soldier",
            Side::Defender,
            SquadOrder::Hold,
            &four(10.0, 10.0),
        )
        .squad("brave", Side::Defender, SquadOrder::Hold, &four(30.0, 10.0))
        .squad(
            "soldier",
            Side::Attacker,
            SquadOrder::Hold,
            &four(10.0, 40.0),
        )
        .squad(
            "soldier",
            Side::Defender,
            SquadOrder::Hold,
            &four(130.0, 10.0),
        )
        .build()
}

fn ids(w: &World) -> Vec<SquadId> {
    w.forces.squads.iter().map(|(id, _)| id).collect()
}

fn morale(w: &World) -> Vec<Scalar> {
    w.forces.squads.iter().map(|(_, s)| s.morale).collect()
}

fn run(w: &mut World, deaths: &[Death], broke: &[Broke]) {
    let mut d = EventQueue::default();
    for x in deaths {
        d.push(*x);
    }
    let mut b = EventQueue::default();
    for x in broke {
        b.push(*x);
    }
    update(
        &mut w.forces.squads,
        &w.rosters,
        &w.behavior.stances,
        &w.combat,
        &w.territory,
        &w.map,
        &w.content,
        &d,
        &b,
    );
}

fn death(w: &World, squad: SquadId) -> Death {
    let agent = w.forces.agents.of_squad(squad).next().unwrap().0;
    Death {
        agent,
        squad,
        at: Vec2::ZERO,
        source: Cause::Blast {
            from: Blast::Mine { structure: 0 },
        },
    }
}

fn suppress(w: &mut World, s: Scalar) {
    for (_, a) in w.forces.agents.iter_mut() {
        a.suppression = s;
    }
    w.rosters.rebuild(&w.forces.agents);
}

fn set_morale(w: &mut World, m: Scalar) {
    for id in ids(w) {
        w.forces.squads.get_mut(id).unwrap().morale = m;
    }
}

#[test]
fn each_death_costs_casualty_over_squad_size_over_nerve() {
    let mut w = world();
    suppress(&mut w, 0.5); // no recovery
    let s = ids(&w);
    let deaths = [death(&w, s[0]), death(&w, s[0]), death(&w, s[1])];
    let before = morale(&w);
    run(&mut w, &deaths, &[]);
    let b = w.content.behavior().clone();
    let drain = 0.5 * b.suppression;
    let after = morale(&w);
    let lost0 = before[0] - after[0];
    assert!(
        (lost0 - (2.0 * b.casualty / 4.0 + drain)).abs() < 1e-5,
        "{lost0}"
    );
    let lost1 = before[1] - after[1];
    assert!(
        (lost1 - (b.casualty / 4.0 + drain) / BRAVE).abs() < 1e-5,
        "{lost1}"
    );
}

#[test]
fn suppression_drains_and_calm_recovers() {
    let mut w = world();
    set_morale(&mut w, 0.5);
    suppress(&mut w, 1.0);
    run(&mut w, &[], &[]);
    let b = w.content.behavior().clone();
    let m = morale(&w);
    assert!((m[0] - (0.5 - b.suppression)).abs() < 1e-6);
    assert!((m[1] - (0.5 - b.suppression / 2.0)).abs() < 1e-6);
    suppress(&mut w, b.calm * 0.5);
    let before = morale(&w);
    run(&mut w, &[], &[]);
    let after = morale(&w);
    // In its own sector, supplied: recovery × `supply.supplied`.
    let supplied = w.content.territory().supplied;
    let expected = before[0] + b.recovery * supplied - b.calm * 0.5 * b.suppression;
    assert!((after[0] - expected).abs() < 1e-6);
}

#[test]
fn supply_speeds_recovery_and_being_cut_off_slows_it() {
    // The defenders stand in their own sector, the attacker in the defender's.
    let mut w = world();
    set_morale(&mut w, 0.5);
    run(&mut w, &[], &[]);
    let (b, t) = (w.content.behavior().clone(), w.content.territory().clone());
    let m = morale(&w);
    assert!((m[0] - (0.5 + b.recovery * t.supplied)).abs() < 1e-6);
    assert!((m[2] - (0.5 + b.recovery * t.cut)).abs() < 1e-6);
}

#[test]
fn a_garrisoned_squad_loses_less() {
    let mut w = world();
    suppress(&mut w, 1.0);
    let s = ids(&w);
    let inside: AgentId = w.forces.agents.of_squad(s[0]).next().unwrap().0;
    let mut stances = Stances::default();
    stances.insert_for_test(
        inside,
        Stance::Seated {
            building: DestructibleId(0),
            seat: 0,
        },
    );
    w.behavior.stances = stances;
    run(&mut w, &[], &[]);
    let m = morale(&w);
    let b = w.content.behavior().clone();
    assert!((1.0 - m[0] - b.suppression * b.garrison).abs() < 1e-6);
    assert!((1.0 - m[2] - b.suppression).abs() < 1e-6);
}

#[test]
fn a_break_shocks_friends_nearby_once() {
    let mut w = world();
    suppress(&mut w, 0.5);
    let s = ids(&w);
    let b = w.content.behavior().clone();
    let at_first = w.rosters.get(s[0]).unwrap().centroid;
    let broke = |squad, side| Broke {
        squad,
        side,
        at: at_first,
    };
    // The first defender breaks. The second (20 m) is shocked; the attacker (30 m) is the
    // enemy; the far defender (120 m) is out of reach; the broken one isn't shocked by itself.
    run(&mut w, &[], &[broke(s[0], Side::Defender)]);
    let m = morale(&w);
    let drain = 0.5 * b.suppression;
    assert!((1.0 - m[0] - drain).abs() < 1e-6);
    assert!((1.0 - m[1] - (drain + b.cascade.shock) / BRAVE).abs() < 1e-6);
    assert!((1.0 - m[2] - drain).abs() < 1e-6);
    assert!((1.0 - m[3] - drain).abs() < 1e-6);
    // Two neighbours breaking in one tick: one shock.
    set_morale(&mut w, 1.0);
    let fake = w.forces.squads.iter().nth(2).unwrap().0;
    run(
        &mut w,
        &[],
        &[broke(s[0], Side::Defender), broke(fake, Side::Defender)],
    );
    let m = morale(&w);
    assert!((1.0 - m[1] - (drain + b.cascade.shock) / BRAVE).abs() < 1e-6);
}

/// `world`'s first defender (10, 10) under full suppression, with support as shipped and
/// `squads` more around it: (side, x, y, soldiers). Returns its morale lost in one tick.
fn lost_with(squads: &[(Side, f32, f32, u8)]) -> Scalar {
    let mut t = TestWorld::new().map(TestMap::open(120, 60)).squad(
        "soldier",
        Side::Defender,
        SquadOrder::Hold,
        &[vec2(10.0, 10.0)],
    );
    for &(side, x, y, n) in squads {
        let men: Vec<Vec2> = (0..n).map(|i| vec2(x + f32::from(i) * 0.5, y)).collect();
        t = t.squad("soldier", side, SquadOrder::Hold, &men);
    }
    let mut w = t.build();
    suppress(&mut w, 1.0);
    run(&mut w, &[], &[]);
    1.0 - morale(&w)[0]
}

#[test]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // `full` is a small count
fn friends_around_steady_a_squad_and_an_enemy_that_outnumbers_it_shakes_it() {
    let w = TestWorld::new().build();
    let b = w.content.behavior().clone();
    let s = b.support;
    let alone = lost_with(&[]);
    assert!((alone - b.suppression).abs() < 1e-6, "{alone}");
    // Half of `full` soldiers in friends within reach: halfway to `steady`.
    let half = (s.full / 2.0) as u8;
    let some = lost_with(&[(Side::Defender, 30.0, 10.0, half)]);
    let expected = b.suppression * (1.0 - (1.0 - s.steady) * Scalar::from(half) / s.full);
    assert!((some - expected).abs() < 1e-6, "{some} vs {expected}");
    // Twice `full` in two squads: no steadier than `full`.
    let many = lost_with(&[
        (Side::Defender, 30.0, 10.0, half * 2),
        (Side::Defender, 10.0, 30.0, half * 2),
    ]);
    assert!((many - b.suppression * s.steady).abs() < 1e-6, "{many}");
    // Friends beyond `radius` don't count.
    let far = lost_with(&[(Side::Defender, 10.0 + s.radius + 5.0, 10.0, half * 2)]);
    assert!((far - alone).abs() < 1e-6, "{far}");
    // Two enemies to one: × 2, but at most `outnumbered`.
    let two = lost_with(&[(Side::Attacker, 30.0, 10.0, 2)]);
    assert!(
        (two - b.suppression * 2.0_f32.min(s.outnumbered)).abs() < 1e-6,
        "{two}"
    );
    let swamped = lost_with(&[(Side::Attacker, 30.0, 10.0, 20)]);
    assert!(
        (swamped - b.suppression * s.outnumbered).abs() < 1e-6,
        "{swamped}"
    );
}

#[test]
fn shaken_friends_give_no_support_and_routed_enemies_no_fright() {
    let mut w = TestWorld::new()
        .map(TestMap::open(120, 60))
        .squad(
            "soldier",
            Side::Defender,
            SquadOrder::Hold,
            &[vec2(10.0, 10.0)],
        )
        .squad(
            "soldier",
            Side::Defender,
            SquadOrder::Hold,
            &[vec2(20.0, 10.0); 1],
        )
        .squad(
            "soldier",
            Side::Attacker,
            SquadOrder::Hold,
            &[vec2(30.0, 10.0), vec2(31.0, 10.0)],
        )
        .build();
    let s = ids(&w);
    let since = w.clock;
    let rally = crate::territory::Rally::Home;
    w.forces.squads.get_mut(s[1]).unwrap().state =
        crate::behavior::SquadState::FallingBack { since, to: rally };
    w.forces.squads.get_mut(s[2]).unwrap().state =
        crate::behavior::SquadState::Routed { since, to: rally };
    suppress(&mut w, 1.0);
    run(&mut w, &[], &[]);
    let b = w.content.behavior().clone();
    assert!((1.0 - morale(&w)[0] - b.suppression).abs() < 1e-6);
}

#[test]
fn a_depleted_squad_facing_many_loses_the_most() {
    let rules = crate::content::SupportDef {
        radius: 60.0,
        full: 40.0,
        steady: 0.5,
        outnumbered: 1.5,
    };
    assert!((support::factor(0.0, 10.0, 0.0, &rules) - 1.0).abs() < 1e-6);
    assert!((support::factor(40.0, 10.0, 0.0, &rules) - 0.5).abs() < 1e-6);
    // A depleted attack: 3 left, 5 friends, 20 enemies: × 20 / 8, capped at 1.5, × 0.9375.
    let f = support::factor(5.0, 3.0, 20.0, &rules);
    assert!((f - 1.5 * (1.0 - 0.5 * 5.0 / 40.0)).abs() < 1e-6, "{f}");
}

proptest! {
    #[test]
    fn morale_stays_in_bounds(
        ticks in prop::collection::vec((0usize..4, 0u32..3, 0.0f32..1.0, any::<bool>()), 1..60)
    ) {
        let mut w = world();
        let s = ids(&w);
        for (squad, dead, suppression, breaks) in ticks {
            suppress(&mut w, suppression);
            let deaths: Vec<Death> = (0..dead).map(|_| death(&w, s[squad])).collect();
            let at = w.rosters.get(s[squad]).unwrap().centroid;
            let broke: Vec<Broke> = if breaks {
                vec![Broke { squad: s[squad], side: Side::Defender, at }]
            } else {
                Vec::new()
            };
            run(&mut w, &deaths, &broke);
            for m in morale(&w) {
                prop_assert!((0.0..=1.0).contains(&m));
            }
        }
        let _ = at(0.0, 0.0);
    }
}
