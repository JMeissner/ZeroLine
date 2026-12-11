//! `useAbility`: each rejection in its order (the asset's included: plan M15, Decision 4),
//! command points for an ability without assets, and the commander's casts.

use super::{rejections, rejections_as};
use crate::core::ids::AbilityDefId;
use crate::core::math::vec2;
use crate::forces::Side;
use crate::orders::{Command, Order, Target};
use crate::testing::{TestMap, TestWorld, rect};
use crate::world::World;

/// 50 × 50 m with an air entry on the west edge, in the assault. The defender has the
/// barrage and the air strike, and no points; the attacker the barrage.
fn base() -> TestWorld {
    TestWorld::shipped()
        .map(TestMap::open(25, 25).air_entry("West air", vec2(0.0, 25.0)))
        .abilities(
            Side::Defender,
            &["artillery_barrage", "air_strike"],
            (0, 10.0, 0),
        )
        .abilities(Side::Attacker, &["artillery_barrage"], (0, 10.0, 0))
}

/// `base` with the defender's gun in the north-west corner and its air control post in the
/// south-west one.
fn world() -> World {
    base()
        .structure("artillery_gun", Side::Defender, 0, 0)
        .structure("air_control_post", Side::Defender, 0, 21)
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
    reason_as(w, Side::Defender, command)
}

fn reason_as(w: &mut World, side: Side, command: Command) -> String {
    let points = [
        w.economy.points(Side::Defender),
        w.economy.points(Side::Attacker),
    ];
    let casts = w.events.cast.len();
    let mut r = rejections_as(w, side, &[command]);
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

/// Starts this tick's casts (`abilities::run`) and clears them, then moves the clock to
/// `t`.
fn fire_and_wait(w: &mut World, t: u32) {
    crate::abilities::run(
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
        w.clock,
        &w.events.cast,
        &mut w.rng,
        &mut crate::core::events::EventQueue::default(),
        &mut crate::core::events::EventQueue::default(),
        &mut crate::core::events::EventQueue::default(),
    );
    w.events.cast.clear();
    w.clock = crate::core::clock::Tick(t);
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
    // The attacker, with no gun and none to buy.
    let c = cast(&w, "artillery_barrage", point(30.0, 30.0));
    assert_eq!(
        reason_as(&mut w, Side::Attacker, c),
        "No Artillery gun left"
    );
}

#[test]
fn the_assets_refuse_in_their_order() {
    // No gun yet, but one for sale.
    let mut w = base().build();
    let at_far = |w: &World| cast(w, "artillery_barrage", point(45.0, 45.0));
    let c = at_far(&w);
    assert_eq!(reason(&mut w, c), "Build an Artillery gun first");
    // Two guns that reach 20 m: one in the north-west corner, one in the south-east one.
    let tuned = |count: u32| {
        base()
            .structure("artillery_gun", Side::Defender, 0, 0)
            .structure("artillery_gun", Side::Defender, 22, 22)
            .tune(move |def| {
                let gun = def
                    .abilities
                    .iter_mut()
                    .find(|a| a.id == "artillery_barrage");
                let assets = gun.unwrap().assets.as_mut().unwrap();
                assets.reach = crate::content::ReachDef::Within { range: 20.0 };
                assets.ammo = crate::content::AmmoDef::Rounds { count };
            })
            .build()
    };
    let mut w = tuned(1);
    let middle = cast(&w, "artillery_barrage", point(25.0, 25.0));
    assert_eq!(
        reason(&mut w, middle),
        "Out of range of your Artillery guns"
    );
    // The south-east gun fires its one round; the north-west one, full, is out of reach.
    let c = at_far(&w);
    assert_eq!(rejections(&mut w, &[c]), Vec::<String>::new());
    let c = at_far(&w);
    assert_eq!(reason(&mut w, c), "Artillery gun ready in 1:05");
    fire_and_wait(&mut w, 70 * 20);
    let c = at_far(&w);
    assert_eq!(reason(&mut w, c), "Your Artillery guns are out of ammo");
    // The other still fires where it reaches.
    let near = cast(&w, "artillery_barrage", point(5.0, 5.0));
    assert_eq!(rejections(&mut w, &[near]), Vec::<String>::new());
}

#[test]
fn a_reload_counts_down_from_the_cast() {
    let mut w = world();
    let c = cast(&w, "artillery_barrage", point(10.0, 10.0));
    assert_eq!(
        rejections(&mut w, std::slice::from_ref(&c)),
        Vec::<String>::new()
    );
    // A second cast in the same tick waits for the first's reload.
    assert_eq!(reason(&mut w, c.clone()), "Artillery gun ready in 1:05");
    fire_and_wait(&mut w, 12 * 20 + 7);
    assert_eq!(reason(&mut w, c.clone()), "Artillery gun ready in 0:53");
    w.clock = crate::core::clock::Tick(65 * 20);
    assert_eq!(rejections(&mut w, &[c]), Vec::<String>::new());
}

#[test]
fn an_ability_without_assets_says_when_before_it_says_points() {
    // A drone with no station: 3 points a flight, the side's own cooldown.
    let mut w = base()
        .abilities(Side::Defender, &["recon_drone"], (5, 10.0, 10))
        .tune(|def| {
            let drone = def.abilities.iter_mut().find(|a| a.id == "recon_drone");
            let drone = drone.unwrap();
            drone.assets = None;
            drone.approach = crate::content::ApproachDef::None;
            drone.carrier = None;
            drone.cost = 3;
        })
        .build();
    let c = cast(&w, "recon_drone", point(10.0, 10.0));
    assert_eq!(
        rejections(&mut w, std::slice::from_ref(&c)),
        Vec::<String>::new()
    );
    assert_eq!(w.economy.points(Side::Defender), 2);
    assert_eq!(reason(&mut w, c.clone()), "Recon drone ready in 0:30");
    fire_and_wait(&mut w, 12 * 20 + 7);
    assert_eq!(reason(&mut w, c.clone()), "Recon drone ready in 0:18");
    w.clock = crate::core::clock::Tick(30 * 20);
    assert_eq!(
        reason(&mut w, c),
        "Not enough command points: needs 3, 2 left"
    );
}

#[test]
fn the_commanders_cast_is_the_attackers_own() {
    let mut w = base()
        .structure("artillery_gun", Side::Defender, 0, 0)
        .structure("artillery_gun", Side::Attacker, 22, 0)
        .build();
    let c = cast(&w, "artillery_barrage", point(30.0, 30.0));
    assert_eq!(
        rejections_as(&mut w, Side::Attacker, std::slice::from_ref(&c)),
        Vec::<String>::new()
    );
    let cast = w.events.cast.iter().next().copied().unwrap();
    assert_eq!(cast.side, Side::Attacker);
    assert_eq!(
        cast.origin,
        crate::abilities::Origin::From {
            at: vec2(47.0, 3.0)
        }
    );
    // The player's barrage is its own: same ability, its own gun.
    assert_eq!(rejections(&mut w, &[c]), Vec::<String>::new());
    let air = cast_line(&w);
    assert_eq!(
        rejections_as(&mut w, Side::Attacker, &[air]),
        ["You don't have Air strike"]
    );
}

fn cast_line(w: &World) -> Command {
    cast(w, "air_strike", line(10.0, 10.0, 20.0, 10.0))
}
