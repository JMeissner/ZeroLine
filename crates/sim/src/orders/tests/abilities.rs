//! `useAbility`: each rejection in its order, costs, and the commander's casts.

use super::{rejections, rejections_as};
use crate::core::clock::Tick;
use crate::core::ids::AbilityDefId;
use crate::core::math::vec2;
use crate::forces::Side;
use crate::orders::{Command, Order, Target};
use crate::testing::{TestWorld, rect};
use crate::world::World;

/// 50 × 50 m, in the assault. The defender has the barrage and the air strike (5 points,
/// one every 10 s, up to 10); the attacker the barrage (3 points).
fn world() -> World {
    TestWorld::shipped()
        .abilities(
            Side::Defender,
            &["artillery_barrage", "air_strike"],
            (5, 10.0, 10),
        )
        .abilities(Side::Attacker, &["artillery_barrage"], (3, 10.0, 6))
        .build()
}

fn id(w: &World, ability: &str) -> AbilityDefId {
    w.content.ability_id(ability).unwrap()
}

fn cast(w: &World, ability: &str, target: Target) -> Command {
    Command::new(Order::UseAbility {
        ability: id(w, ability),
        target,
    })
}

fn point(x: f32, y: f32) -> Target {
    Target::Point { at: vec2(x, y) }
}

fn line(x: f32, y: f32, tx: f32, ty: f32) -> Target {
    Target::Line {
        from: vec2(x, y),
        toward: vec2(tx, ty),
    }
}

/// The one reason `command` is rejected for, checking nothing was spent or cast.
fn reason(w: &mut World, command: Command) -> String {
    let points = [
        w.economy.points(Side::Defender),
        w.economy.points(Side::Attacker),
    ];
    let casts = w.events.cast.len();
    let mut r = rejections(w, &[command]);
    assert_eq!(r.len(), 1, "{r:?}");
    assert_eq!(
        points,
        [
            w.economy.points(Side::Defender),
            w.economy.points(Side::Attacker)
        ]
    );
    assert_eq!(w.events.cast.len(), casts);
    r.remove(0)
}

#[test]
fn the_assault_must_have_started() {
    let mut w = TestWorld::shipped()
        .prep(100, rect(0, 0, 5, 5))
        .abilities(Side::Defender, &["artillery_barrage"], (5, 10.0, 10))
        .build();
    let c = cast(&w, "artillery_barrage", point(10.0, 10.0));
    assert_eq!(reason(&mut w, c), "The assault hasn't started");
}

#[test]
fn each_rejection_in_its_order() {
    let mut w = world();
    let drone = cast(&w, "recon_drone", point(10.0, 10.0));
    assert_eq!(reason(&mut w, drone), "You don't have Recon drone");
    let unknown = Command::new(Order::UseAbility {
        ability: AbilityDefId(40),
        target: point(1.0, 1.0),
    });
    assert_eq!(reason(&mut w, unknown), "no such ability: 40");
    let c = cast(&w, "air_strike", point(10.0, 10.0));
    assert_eq!(reason(&mut w, c), "Air strike needs a line");
    let c = cast(&w, "artillery_barrage", line(1.0, 1.0, 2.0, 2.0));
    assert_eq!(reason(&mut w, c), "Artillery barrage needs a point");
    let c = cast(&w, "artillery_barrage", point(60.0, 10.0));
    assert_eq!(reason(&mut w, c), "Outside the map");
    let c = cast(&w, "air_strike", line(-1.0, 10.0, 10.0, 10.0));
    assert_eq!(reason(&mut w, c), "Outside the map");
    let c = cast(&w, "air_strike", line(10.0, 10.0, 10.1, 10.0));
    assert_eq!(reason(&mut w, c), "Drag to aim Air strike");
    // A line may run off the map: only its start must be on it.
    let c = cast(&w, "air_strike", line(10.0, 10.0, 90.0, 10.0));
    assert_eq!(rejections(&mut w, &[c]), Vec::<String>::new());
    assert_eq!(w.economy.points(Side::Defender), 0);
    let c = cast(&w, "artillery_barrage", point(10.0, 10.0));
    assert_eq!(
        reason(&mut w, c),
        "Not enough command points: needs 3, 0 left"
    );
}

#[test]
fn an_unready_ability_says_when_before_it_says_points() {
    let mut w = world();
    let barrage = id(&w, "artillery_barrage");
    let c = cast(&w, "artillery_barrage", point(10.0, 10.0));
    assert_eq!(
        rejections(&mut w, std::slice::from_ref(&c)),
        Vec::<String>::new()
    );
    assert_eq!(w.economy.points(Side::Defender), 2);
    // A second cast in the same tick waits for the first's cooldown.
    assert_eq!(reason(&mut w, c.clone()), "Artillery barrage ready in 0:45");
    w.events.cast.clear();
    w.abilities = crate::abilities::Abilities::new(&w.content);
    crate::abilities::run(
        &mut w.abilities,
        &mut w.effects,
        &w.content,
        0.0,
        Tick(0),
        &{
            let mut q = crate::core::events::EventQueue::default();
            q.push(crate::core::events::Cast {
                side: Side::Defender,
                ability: barrage,
                target: point(10.0, 10.0),
            });
            q
        },
        &mut w.rng,
        &mut crate::core::events::EventQueue::default(),
        &mut crate::core::events::EventQueue::default(),
    );
    w.clock = Tick(12 * 20 + 7);
    assert_eq!(reason(&mut w, c.clone()), "Artillery barrage ready in 0:33");
    w.clock = Tick(45 * 20);
    assert_eq!(
        reason(&mut w, c),
        "Not enough command points: needs 3, 2 left"
    );
}

#[test]
fn the_commanders_cast_spends_the_attackers_points() {
    let mut w = world();
    let c = cast(&w, "artillery_barrage", point(30.0, 30.0));
    assert_eq!(
        rejections_as(&mut w, Side::Attacker, std::slice::from_ref(&c)),
        Vec::<String>::new()
    );
    assert_eq!(w.economy.points(Side::Attacker), 0);
    assert_eq!(w.economy.points(Side::Defender), 5);
    let cast = w.events.cast.iter().next().copied().unwrap();
    assert_eq!(cast.side, Side::Attacker);
    // The player's barrage is its own: same ability, the other side's cooldown and points.
    assert_eq!(rejections(&mut w, &[c]), Vec::<String>::new());
    assert_eq!(w.economy.points(Side::Defender), 2);
    let air = cast_line(&w);
    assert_eq!(
        rejections_as(&mut w, Side::Attacker, &[air]),
        ["You don't have Air strike"]
    );
}

fn cast_line(w: &World) -> Command {
    cast(w, "air_strike", line(10.0, 10.0, 20.0, 10.0))
}
