//! Flight, carriers and hits, one rule each (plan M18), on hand-built stores: each tick runs
//! the strikes, then the flight, then the hits, as the tick does.

use crate::abilities::{EffectSource, Origin, Reload, run};
use crate::air::{Air, apply_hits, fly};
use crate::content::Content;
use crate::core::clock::Tick;
use crate::core::events::{AirHit, Blast, Cast, EventQueue, Explosion};
use crate::core::ids::{AircraftId, WeaponDefId};
use crate::core::math::{Vec2, vec2};
use crate::forces::Side;
use crate::orders::Target;
use crate::output::PresentationEvent;
use crate::testing::{TestMap, TestWorld};
use crate::world::World;

pub(super) const SECOND: u32 = 20;
/// When the air strike's first bomb falls: its flight in from 200 m away at 120 m/s,
/// rounded up to a tick, then its 2 s warning.
const FIRST_BOMB: u32 = 34 + 2 * SECOND;

/// A 400 × 200 m open map.
fn world() -> World {
    TestWorld::new().map(TestMap::open(200, 100)).build()
}

/// The air strike along y = 100 from x = 200 toward +x, flown in from (0, 100).
fn air_strike(w: &World) -> Cast {
    Cast {
        side: Side::Defender,
        ability: w.content.ability_id("air_strike").unwrap(),
        target: Target::Line {
            from: vec2(200.0, 100.0),
            toward: vec2(300.0, 100.0),
        },
        reload: Reload::Side,
        origin: Origin::From {
            at: vec2(0.0, 100.0),
        },
    }
}

/// The recon drone over (200, 100), from its station at (20, 20).
fn drone(w: &World) -> Cast {
    Cast {
        side: Side::Attacker,
        ability: w.content.ability_id("recon_drone").unwrap(),
        target: Target::Point {
            at: vec2(200.0, 100.0),
        },
        reload: Reload::Side,
        origin: Origin::From {
            at: vec2(20.0, 20.0),
        },
    }
}

/// What one tick did.
#[derive(Default)]
pub(super) struct Tick1 {
    pub(super) blasts: Vec<Explosion>,
    pub(super) events: Vec<PresentationEvent>,
}

/// One tick at `t`: the strikes (with `casts`), the flight, then `hits` on aircraft.
pub(super) fn tick(w: &mut World, t: u32, casts: &[Cast], hits: &[AirHit]) -> Tick1 {
    let mut queue = EventQueue::default();
    for &c in casts {
        queue.push(c);
    }
    let (mut launches, mut explosions, mut out) = (
        EventQueue::default(),
        EventQueue::default(),
        EventQueue::default(),
    );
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
        &queue,
        &mut w.rng,
        &mut launches,
        &mut explosions,
        &mut out,
    );
    let mut air_hits = EventQueue::default();
    fly(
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
            air_hits: &mut air_hits,
            out: &mut out,
        },
    );
    for &h in hits {
        air_hits.push(h);
    }
    apply_hits(&mut w.air, &w.content, Tick(t), &air_hits, &mut out);
    Tick1 {
        blasts: explosions.drain().collect(),
        events: out.drain().collect(),
    }
}

/// The only aircraft in the air.
pub(super) fn only(air: &Air) -> (AircraftId, Vec2) {
    let mut all = air.iter();
    let (id, a) = all.next().expect("one aircraft");
    assert!(all.next().is_none(), "only one aircraft");
    (id, a.pos)
}

pub(super) fn hit(id: AircraftId, damage: f32) -> AirHit {
    AirHit {
        aircraft: id,
        damage,
        side: Side::Attacker,
        weapon: WeaponDefId(0),
    }
}

pub(super) fn bombs(blasts: &[Explosion]) -> usize {
    blasts
        .iter()
        .filter(|b| matches!(b.from, Blast::Ability { .. }))
        .count()
}

#[test]
fn a_plane_is_over_each_bomb_as_it_falls_and_its_strike_is_unchanged() {
    let mut w = world();
    let c = air_strike(&w);
    let mut first = None;
    let mut dropped = 0;
    for t in 0..40 * SECOND {
        let casts = if t == 0 { vec![c] } else { vec![] };
        let done = tick(&mut w, t, &casts, &[]);
        for b in done
            .blasts
            .iter()
            .filter(|b| matches!(b.from, Blast::Ability { .. }))
        {
            let (_, plane) = only(&w.air);
            let (at, _) = b.area.circle();
            // Over its bomb, give or take one tick of flight.
            assert!((plane - at).length() < 6.0, "plane {plane:?}, bomb {at:?}");
            first.get_or_insert(t);
            dropped += 1;
        }
    }
    assert_eq!(dropped, 16);
    // The first bomb falls when it did before aircraft existed.
    assert_eq!(first, Some(FIRST_BOMB));
    assert!(w.air.is_empty(), "it flew off the map");
}

#[test]
fn a_drone_circles_while_its_reveal_lasts_then_flies_home() {
    let mut w = world();
    let c = drone(&w);
    tick(&mut w, 0, &[c], &[]);
    for t in 1..=10 * SECOND {
        tick(&mut w, t, &[], &[]);
    }
    let (_, at) = only(&w.air);
    let orbit = 100.0 * crate::air::flight::ORBIT_SHARE;
    assert!(
        ((at - vec2(200.0, 100.0)).length() - orbit).abs() < 0.5,
        "{at:?}"
    );
    assert_eq!(w.effects.len(), 1);
    // The reveal ends at 24 s; then it flies home at 40 m/s and lands.
    let mut t = 10 * SECOND;
    while !w.air.is_empty() {
        t += 1;
        tick(&mut w, t, &[], &[]);
        assert!(t < 60 * SECOND, "the drone never got home");
    }
    assert!(t > 24 * SECOND);
    assert_eq!(w.effects.len(), 0);
}

#[test]
fn a_downed_plane_drops_nothing_more_falls_and_crashes() {
    let mut w = world();
    let c = air_strike(&w);
    let first = FIRST_BOMB;
    let mut dropped = 0;
    for t in 0..=first + 3 {
        let casts = if t == 0 { vec![c] } else { vec![] };
        dropped += bombs(&tick(&mut w, t, &casts, &[]).blasts);
    }
    assert!(dropped > 0 && dropped < 16);
    let (id, _) = only(&w.air);
    let shot = tick(&mut w, first + 4, &[], &[hit(id, 10_000.0)]);
    assert!(shot.events.iter().any(|e| matches!(
        e,
        PresentationEvent::AircraftDowned {
            side: Side::Defender,
            by: Side::Attacker,
            ..
        }
    )));
    dropped += bombs(&shot.blasts);
    assert!(w.air.get(id).unwrap().falling());
    let fall = w.content.air().fall.0;
    let mut crashed = Vec::new();
    for t in first + 5..first + 5 + 20 * SECOND {
        let done = tick(&mut w, t, &[], &[]);
        dropped += bombs(&done.blasts);
        crashed.extend(
            done.blasts
                .iter()
                .filter(|b| matches!(b.from, Blast::Crash { .. }))
                .map(|b| (t, b.area.circle().0)),
        );
    }
    assert!(dropped < 16, "a downed plane's bombs don't fall");
    assert_eq!(crashed.len(), 1);
    assert_eq!(crashed[0].0, first + 4 + fall);
    assert!(w.air.is_empty());
    assert_eq!(w.abilities.strikes().count(), 0, "its strike still ends");
}

#[test]
fn a_damaged_plane_drops_off_its_points_within_the_spread() {
    let run_bombs = |damage: f32| {
        let mut w = world();
        let c = air_strike(&w);
        let mut points = Vec::new();
        for t in 0..40 * SECOND {
            let casts = if t == 0 { vec![c] } else { vec![] };
            let hits: Vec<AirHit> = if t == 5 {
                w.air.iter().map(|(id, _)| hit(id, damage)).collect()
            } else {
                vec![]
            };
            let done = tick(&mut w, t, &casts, &hits);
            points.extend(
                done.blasts
                    .iter()
                    .filter(|b| matches!(b.from, Blast::Ability { .. }))
                    .map(|b| b.area.circle().0),
            );
        }
        (points, w.content)
    };
    let (clean, _) = run_bombs(0.0);
    let (hurt, content): (Vec<Vec2>, Content) = run_bombs(150.0);
    assert_eq!(clean.len(), 16);
    assert_eq!(hurt.len(), 16);
    let spread = content.air().damaged_scatter * 0.5;
    let mut off = 0;
    for (a, b) in clean.iter().zip(&hurt) {
        let d = (*a - *b).length();
        assert!(d <= spread + 1e-3, "{d} > {spread}");
        off += usize::from(d > 1.0);
    }
    assert!(off > 8, "most land off their point");
}

#[test]
fn a_downed_drone_ends_its_reveal() {
    let mut w = world();
    let c = drone(&w);
    for t in 0..=6 * SECOND {
        let casts = if t == 0 { vec![c] } else { vec![] };
        tick(&mut w, t, &casts, &[]);
    }
    let (_, e) = w.effects.iter().next().expect("the reveal");
    let EffectSource::Carried(id) = e.source else {
        panic!("carried by its drone");
    };
    tick(&mut w, 6 * SECOND + 1, &[], &[hit(id, 1_000.0)]);
    tick(&mut w, 6 * SECOND + 2, &[], &[]);
    assert_eq!(w.effects.len(), 0);
    // A drone just breaks up: no blast when it comes down.
    let mut blasts = 0;
    for t in 6 * SECOND + 3..20 * SECOND {
        blasts += tick(&mut w, t, &[], &[]).blasts.len();
    }
    assert_eq!(blasts, 0);
    assert!(w.air.is_empty());
}

#[test]
fn a_miss_or_a_hit_on_a_falling_aircraft_does_nothing() {
    let mut w = world();
    let c = drone(&w);
    tick(&mut w, 0, &[c], &[]);
    let (id, _) = only(&w.air);
    let full = w.air.get(id).unwrap().health;
    tick(&mut w, 1, &[], &[hit(id, 0.0)]);
    assert_eq!(w.air.get(id).unwrap().health, full);
    tick(&mut w, 2, &[], &[hit(id, 1_000.0)]);
    let down = tick(&mut w, 3, &[], &[hit(id, 1_000.0)]);
    assert!(
        !down
            .events
            .iter()
            .any(|e| matches!(e, PresentationEvent::AircraftDowned { .. })),
        "shot down once"
    );
}

/// The cruise missile onto (200, 100), from (0, 100): 200 m at 70 m/s, rounded up to a tick.
fn missile(w: &World) -> Cast {
    Cast {
        ability: w.content.ability_id("cruise_missile").unwrap(),
        target: Target::Point {
            at: vec2(200.0, 100.0),
        },
        ..air_strike(w)
    }
}
const MISSILE_LANDS: u32 = 58;

#[test]
fn a_cruise_missile_flies_straight_in_and_is_spent_on_its_impact() {
    let mut w = world();
    let c = missile(&w);
    let mut landed = Vec::new();
    let mut events = Vec::new();
    for t in 0..10 * SECOND {
        let casts = if t == 0 { vec![c] } else { vec![] };
        let done = tick(&mut w, t, &casts, &[]);
        if t + 1 == MISSILE_LANDS {
            let (_, at) = only(&w.air);
            assert!((at - vec2(200.0, 100.0)).length() < 5.0, "{at:?}");
            assert!((at.y - 100.0).abs() < 1e-3, "straight in: {at:?}");
        }
        landed.extend(
            done.blasts
                .iter()
                .filter(|b| matches!(b.from, Blast::Ability { .. }))
                .map(|b| (t, b.area.circle().0)),
        );
        events.extend(done.events);
        if t >= MISSILE_LANDS {
            assert!(w.air.is_empty(), "spent at tick {t}");
        }
    }
    assert_eq!(landed, [(MISSILE_LANDS, vec2(200.0, 100.0))]);
    assert!(
        !events.iter().any(|e| matches!(
            e,
            PresentationEvent::AircraftCrashed { .. } | PresentationEvent::AircraftDowned { .. }
        )),
        "it didn't crash"
    );
}

#[test]
fn a_cruise_missile_shot_down_does_nothing_where_it_falls() {
    let mut w = world();
    let c = missile(&w);
    tick(&mut w, 0, &[c], &[]);
    let (id, _) = only(&w.air);
    let mut blasts = tick(&mut w, 1, &[], &[hit(id, 1_000.0)]).blasts;
    assert!(w.air.get(id).unwrap().falling());
    for t in 2..10 * SECOND {
        blasts.extend(tick(&mut w, t, &[], &[]).blasts);
    }
    assert!(blasts.is_empty(), "{blasts:?}");
    assert!(w.air.is_empty());
    assert_eq!(w.abilities.strikes().count(), 0);
}
