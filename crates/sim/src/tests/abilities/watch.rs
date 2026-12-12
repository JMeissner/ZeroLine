//! M21's watchers through the full pipeline: the loitering munition waits for a vehicle its
//! side can't see and kills it, and the armor radar sweep shows a tank in a wood but not the
//! riflemen beside it. (The AWACS and fighter cover: `air/station_tests.rs`.)

use super::{cast, explosions, point, road, run, with_buildings};
use crate::core::events::Blast;
use crate::core::math::{Vec2, vec2};
use crate::forces::{Side, SquadOrder};
use crate::output::PresentationEvent;
use crate::testing::{TestMap, TestWorld};
use crate::world::World;

/// Where the only squad of `unit` has its first soldier, if it's alive.
fn first_of(w: &World, unit: &str) -> Option<Vec2> {
    let unit = w.content.unit_id(unit).unwrap();
    let (id, _) = w.forces.squads.iter().find(|(_, s)| s.unit == unit)?;
    w.forces.agents.of_squad(id).next().map(|(_, a)| a.pos)
}

#[test]
fn the_munition_waits_for_a_vehicle_and_kills_it_unseen() {
    // An enemy Humvee 50 m west of the zone's edge drives east through it; the defender has
    // no soldiers to see it with.
    let zone = vec2(150.0, 40.0);
    let mut w = with_buildings(TestWorld::shipped().map(road()).abilities(
        Side::Defender,
        &["loitering_munition"],
        (10, 5.0, 10),
    ))
    .squad(
        "humvee",
        Side::Attacker,
        SquadOrder::Assault {
            to: vec2(195.0, 40.0),
        },
        &[vec2(zone.x - 130.0, 40.0)],
    )
    .build();
    let munition = cast(&w, "loitering_munition", point(zone));
    let id = w.content.ability_id("loitering_munition").unwrap().0;
    let mut events = Vec::new();
    let mut entered = None;
    for t in 0..30 * 20 {
        let now = if t == 0 {
            vec![(0, munition.clone())]
        } else {
            Vec::new()
        };
        let before = first_of(&w, "humvee");
        events.extend(run(&mut w, 1, now).into_iter().map(|(_, es)| (t, es)));
        if let Some(at) = before
            && (at - zone).length() <= 80.0
        {
            entered.get_or_insert(t);
        }
    }
    let mine: Vec<_> = events
        .iter()
        .map(|(t, es)| {
            let es = es
                .iter()
                .filter(|e| {
                    matches!(e, PresentationEvent::Explosion {
                        from: Blast::Ability { ability, .. }, ..
                    } if *ability == id)
                })
                .cloned()
                .collect();
            (*t, es)
        })
        .collect();
    let landed = explosions(&mine);
    let [(t, _)] = landed[..] else {
        panic!("one dive: {landed:?}")
    };
    let entered = entered.expect("the Humvee came into the zone");
    assert!(t > entered && t > 3 * 20, "after it came ({entered}): {t}");
    assert_eq!(first_of(&w, "humvee"), None, "the Humvee is destroyed");
}

/// 200 × 80 m: open, with a wood from x = 120 to 180 m along the middle (y 30–50 m).
fn wooded() -> TestMap {
    let rows: Vec<String> = (0..40)
        .map(|y| {
            (0..100)
                .map(|x| {
                    if (15..25).contains(&y) && (60..90).contains(&x) {
                        'T'
                    } else {
                        '.'
                    }
                })
                .collect()
        })
        .collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    TestMap::rows(&rows)
}

#[test]
fn the_sweep_shows_a_tank_in_a_wood_but_not_the_riflemen_beside_it() {
    let tank_at = vec2(150.0, 40.0);
    let mut w = with_buildings(TestWorld::shipped().map(wooded()).abilities(
        Side::Defender,
        &["armor_radar_sweep"],
        (10, 5.0, 10),
    ))
    .squad("tank", Side::Attacker, SquadOrder::Hold, &[tank_at])
    .squad(
        "rifle_squad",
        Side::Attacker,
        SquadOrder::Hold,
        &[vec2(150.0, 15.0), vec2(152.0, 15.0)],
    )
    .build();
    let sweep = cast(&w, "armor_radar_sweep", point(vec2(100.0, 40.0)));
    let seen = |w: &World| {
        let tank = first_of(w, "tank").unwrap();
        let rifle = first_of(w, "rifle_squad").unwrap();
        (
            w.vision.sees(Side::Defender, tank),
            w.vision.sees(Side::Defender, rifle),
        )
    };
    run(&mut w, 1, vec![(0, sweep)]);
    assert_eq!(seen(&w), (false, false), "before the sweep");
    run(&mut w, 2 * 20, Vec::new());
    assert_eq!(seen(&w), (true, false), "the tank, not the riflemen");
    run(&mut w, 8 * 20, Vec::new());
    assert_eq!(seen(&w), (false, false), "after it");
}
