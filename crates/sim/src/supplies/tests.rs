use super::*;
use crate::core::math::vec2;
use crate::orders::{Command, Order};
use crate::testing::{TestWorld, rect, step};
use crate::world::World;

/// A world whose kills pay `bounty` of the dead soldier's worth (a test soldier: 25).
fn world(bounty: Scalar) -> World {
    let mut w = TestWorld::new().build();
    w.mission.supplies.bounty = bounty;
    w
}

fn killed(side: Side, by: Cause) -> PresentationEvent {
    PresentationEvent::Killed {
        at: vec2(1.0, 1.0),
        heading: 0.0,
        unit: 0,
        side,
        by,
    }
}

fn shot(side: Side) -> PresentationEvent {
    killed(side, Cause::Weapon { weapon: 0 })
}

fn paid(w: &World, supplies: &mut Supplies, events: &[PresentationEvent]) {
    let mut queue = EventQueue::default();
    for e in events {
        queue.push(e.clone());
    }
    earn(supplies, &queue, &w.content, &w.mission);
}

#[test]
fn paying_and_refunding_keep_the_budget_exact() {
    let mut s = Supplies::new(PerSide {
        defender: 200,
        attacker: 0,
    });
    assert_eq!(s.pay(Side::Defender, 120), Ok(()));
    assert_eq!(
        s.pay(Side::Defender, 120),
        Err("Not enough budget: needs 120, 80 left".into())
    );
    s.refund(Side::Defender, 120);
    assert_eq!(s.stock(Side::Defender), 200);
    // Prep's purchases aren't the assault's.
    assert_eq!(s.spent(Side::Defender), 0);
    assert_eq!(s.spend(Side::Defender, 150), Ok(()));
    assert_eq!(
        s.spend(Side::Defender, 51),
        Err("Not enough Supplies: needs 51, 50 left".into())
    );
    assert_eq!(
        (s.stock(Side::Defender), s.spent(Side::Defender)),
        (50, 150)
    );
}

#[test]
fn a_kill_pays_the_other_side_its_share_and_the_fraction_is_kept() {
    let w = world(0.5);
    let mut s = Supplies::default();
    paid(&w, &mut s, &[shot(Side::Attacker)]);
    assert_eq!(s.stock(Side::Defender), 12, "half of 25");
    assert!((s.toward(Side::Defender) - 0.5).abs() < 1e-6);
    paid(&w, &mut s, &[shot(Side::Attacker)]);
    assert_eq!(s.earned(Side::Defender), 25, "12.5 twice");
    assert_eq!(s.toward(Side::Defender), 0.0);
    assert_eq!(s.earned(Side::Attacker), 0);
    paid(&w, &mut s, &[shot(Side::Defender)]);
    assert_eq!(s.stock(Side::Attacker), 12);
}

#[test]
fn friendly_fire_pays_nobody_and_a_mine_or_a_crash_pays_the_other_side() {
    let w = world(1.0);
    let blast = |from| Cause::Blast { from };
    let mut s = Supplies::default();
    let side = Side::Attacker;
    paid(
        &w,
        &mut s,
        &[
            killed(side, blast(Blast::Ability { ability: 0, side })),
            killed(side, blast(Blast::Weapon { weapon: 0, side })),
        ],
    );
    assert_eq!(s, Supplies::default());
    let other = side.other();
    paid(
        &w,
        &mut s,
        &[
            killed(
                side,
                blast(Blast::Ability {
                    ability: 0,
                    side: other,
                }),
            ),
            killed(side, blast(Blast::Mine { structure: 0 })),
            killed(side, blast(Blast::Demolition)),
            killed(side, blast(Blast::Crash { aircraft: 0, side })),
        ],
    );
    assert_eq!(s.earned(Side::Defender), 100);
    assert_eq!(s.earned(Side::Attacker), 0);
}

#[test]
fn what_prep_left_is_there_in_the_assault() {
    let mut w = TestWorld::new().prep(340, rect(0, 0, 5, 5)).build();
    assert_eq!(w.supplies.stock(Side::Defender), 340);
    step(&mut w, &[Command::new(Order::StartAssault)]);
    step(&mut w, &[]);
    assert_eq!(w.supplies.stock(Side::Defender), 340);
    assert_eq!(w.supplies.earned(Side::Defender), 0);
}

#[test]
fn a_unit_cools_down_after_it_was_bought() {
    let w = TestWorld::new()
        .tune(|c| c.units[0].recruit.cooldown = 10.0)
        .build();
    let (soldier, jeep) = (UnitDefId(0), UnitDefId(1));
    let mut s = Supplies::default();
    let left = |s: &Supplies, side, unit, now| s.cooling(side, unit, &w.content, Tick(now)).0;
    assert_eq!(left(&s, Side::Defender, soldier, 0), 0);
    s.note_recruit(Side::Defender, soldier, Tick(100));
    assert_eq!(left(&s, Side::Defender, soldier, 100), 200);
    assert_eq!(left(&s, Side::Defender, soldier, 250), 50);
    assert_eq!(left(&s, Side::Defender, soldier, 300), 0);
    assert_eq!(left(&s, Side::Attacker, soldier, 100), 0);
    assert_eq!(left(&s, Side::Defender, jeep, 100), 0);
}
