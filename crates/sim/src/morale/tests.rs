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
/// a fourth, a defender 100 m away. The second defender has nerve 2.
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
