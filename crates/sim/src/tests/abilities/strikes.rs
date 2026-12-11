//! The strike family (plan M20) through the full pipeline: the guided bomb follows a vehicle
//! that drove on during its flight in, the dumb bomb lands where it was aimed, the rockets
//! fall on the group the side sees, and one air control post's strikes reload apart. (The
//! cruise missile's flight: `air/tests.rs`.)

use super::{cast, explosions, point, reasons, road, run, with_buildings};
use crate::core::math::{Vec2, vec2};
use crate::forces::{Side, SquadOrder};
use crate::output::PresentationEvent;
use crate::testing::TestWorld;
use crate::tests::matchups::line;
use crate::world::World;

/// The defender casts all four; a rifle squad of its own watches from the north. An enemy
/// Humvee at (150, 50) drives east to (190, 50).
fn world() -> World {
    with_buildings(TestWorld::shipped().map(road()).abilities(
        Side::Defender,
        &[
            "rocket_strike",
            "dumb_bomb",
            "guided_bomb",
            "cruise_missile",
        ],
        (10, 5.0, 10),
    ))
    .squad(
        "rifle_squad",
        Side::Defender,
        SquadOrder::Hold,
        &line(150.0, 12.0, 10),
    )
    .squad(
        "humvee",
        Side::Attacker,
        SquadOrder::Assault {
            to: vec2(190.0, 50.0),
        },
        &[vec2(150.0, 50.0)],
    )
    .build()
}

/// Where the Humvee is.
fn humvee(w: &World) -> Vec2 {
    let unit = w.content.unit_id("humvee").unwrap();
    let squad = w.forces.squads.iter().find(|(_, s)| s.unit == unit);
    let (id, _) = squad.expect("the Humvee is alive");
    w.forces.agents.of_squad(id).next().unwrap().1.pos
}

/// The strike's own blasts (not the Humvee's or the riflemen's shots): `(tick, where)`.
fn blasts(events: &[(u32, Vec<PresentationEvent>)], w: &World, ability: &str) -> Vec<(u32, Vec2)> {
    let id = w.content.ability_id(ability).unwrap().0;
    let mine: Vec<_> = events
        .iter()
        .map(|(t, es)| {
            let es = es
                .iter()
                .filter(|e| {
                    matches!(e, PresentationEvent::Explosion {
                        from: crate::core::events::Blast::Ability { ability, .. }, ..
                    } if *ability == id)
                })
                .cloned()
                .collect();
            (*t, es)
        })
        .collect();
    explosions(&mine)
}

#[test]
fn the_guided_bomb_follows_a_vehicle_and_the_dumb_bomb_does_not() {
    let start = vec2(150.0, 50.0);
    let mut w = world();
    let guided = cast(&w, "guided_bomb", point(start));
    let mut events = Vec::new();
    let mut at_blast = None;
    // Where the snapshot (the enemy's view) said it would land, as late as it says.
    let mut told = None;
    for t in 0..8 * 20 {
        let before = humvee(&w);
        let snapshot = crate::output::snapshot(&w, crate::output::View::of(Side::Attacker));
        if let Some(i) = snapshot.incoming().find(|i| i.ticks == 1) {
            told = Some(i.at);
        }
        let now = if t == 0 {
            vec![(0, guided.clone())]
        } else {
            Vec::new()
        };
        let tick = run(&mut w, 1, now);
        if blasts(&tick, &w, "guided_bomb").is_empty() {
            events.extend(tick);
            continue;
        }
        at_blast = Some(before);
        events.extend(tick);
        break;
    }
    let landed = blasts(&events, &w, "guided_bomb");
    let [(_, at)] = landed[..] else {
        panic!("one guided bomb: {landed:?}")
    };
    let humvee_at = at_blast.expect("the bomb fell");
    assert!(
        (humvee_at - start).length() > 10.0,
        "the Humvee drove on: {humvee_at:?}"
    );
    assert!(
        (at - humvee_at).length() < 0.5,
        "on the Humvee: {at:?} vs {humvee_at:?}"
    );
    // Told the tick before its last (`incoming` lists impacts one tick ahead or more): one
    // tick of the Humvee's drive off.
    let told = told.expect("the snapshot told it");
    assert!((told - at).length() < 0.5, "told {told:?}, landed {at:?}");

    let mut w = world();
    let dumb = cast(&w, "dumb_bomb", point(start));
    let events = run(&mut w, 8 * 20, vec![(0, dumb)]);
    let landed = blasts(&events, &w, "dumb_bomb");
    assert_eq!(landed.len(), 1, "{landed:?}");
    assert!((landed[0].1 - start).length() < 1e-3, "where it was aimed");
}

#[test]
fn rockets_fall_on_the_group_the_side_sees() {
    // A rifle squad of the enemy's bunched at (100, 60), none of its vehicles in the zone.
    let group = vec2(100.0, 60.0);
    let mut w = with_buildings(TestWorld::shipped().map(road()).abilities(
        Side::Defender,
        &["rocket_strike"],
        (10, 5.0, 10),
    ))
    .squad(
        "rifle_squad",
        Side::Defender,
        SquadOrder::Hold,
        &line(100.0, 12.0, 10),
    )
    .squad(
        "rifle_squad",
        Side::Attacker,
        SquadOrder::Hold,
        &line(group.x, group.y, 6),
    )
    .build();
    // Aimed 30 m off the group: the zone (40 m) takes it in.
    let rockets = cast(&w, "rocket_strike", point(vec2(130.0, 50.0)));
    let events = run(&mut w, 8 * 20, vec![(0, rockets)]);
    let landed = blasts(&events, &w, "rocket_strike");
    assert_eq!(landed.len(), 12, "{landed:?}");
    // Within the spread (8 m) of the group's middle (and the squad's width) while it lives;
    // once the rockets have killed it, round the zone's center.
    let center = vec2(130.0, 50.0);
    assert!((landed[0].1 - group).length() < 8.0 + 6.0, "{landed:?}");
    for (_, at) in &landed {
        let on_group = (*at - group).length() < 8.0 + 6.0;
        let on_center = (*at - center).length() < 8.0 + 1e-3;
        assert!(on_group || on_center, "{at:?}");
    }
}

#[test]
fn one_posts_strikes_reload_apart_and_the_snapshot_tells_each() {
    let mut w = world();
    let at = point(vec2(150.0, 50.0));
    // Two strikes from the one post in one tick: both go.
    let rockets = cast(&w, "rocket_strike", at);
    let missile = cast(&w, "cruise_missile", at);
    let out = crate::testing::step(&mut w, &[rockets.clone(), missile]);
    assert_eq!(reasons(&out), Vec::<String>::new());
    assert_eq!(w.abilities.strikes().count(), 2);
    // The rockets again: reloading. The guided bomb from the same post: ready.
    let out = crate::testing::step(&mut w, &[rockets]);
    assert_eq!(reasons(&out), ["Air control post ready in 1:00"]);
    let guided = cast(&w, "guided_bomb", at);
    assert_eq!(
        reasons(&crate::testing::step(&mut w, &[guided])),
        Vec::<String>::new()
    );

    // The defender's snapshot: one record per strike from the post, each its own reload;
    // the post's own word the soonest ready (the dumb bomb, never cast).
    let s = crate::output::snapshot(&w, crate::output::View::of(Side::Defender));
    let structures: Vec<_> = s.structures().collect();
    let post = w.content.structure_id("air_control_post").unwrap();
    let records: Vec<_> = s
        .assets()
        .filter(|a| structures[a.structure as usize].def == post.0)
        .collect();
    let ready = |id: &str| {
        let def = w.content.ability_id(id).unwrap().0;
        records.iter().find(|a| a.def == def).map(|a| a.ready)
    };
    assert_eq!(records.len(), 4, "{records:?}");
    assert_eq!(ready("dumb_bomb"), Some(0));
    assert!(ready("rocket_strike").unwrap() > 50 * 20);
    assert!(ready("cruise_missile").unwrap() > 40 * 20);
    assert!(ready("guided_bomb").unwrap() > 85 * 20);
    let word = structures
        .iter()
        .find(|r| r.def == post.0)
        .and_then(|r| r.asset);
    assert_eq!(word.map(|(ready, _)| ready), Some(0));
}
