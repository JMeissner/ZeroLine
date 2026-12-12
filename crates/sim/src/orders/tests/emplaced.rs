//! An emplaced gun (the AT gun): bought in prep at a point facing a way, and never moved.

use super::*;
use crate::behavior::SquadState;
use crate::core::math::Vec2;
use crate::territory::Rally;

fn emplacement(from: Vec2, toward: Vec2) -> Place {
    Place::Emplacement { at: from, toward }
}

/// The world with an AT gun placed at (40, 20) m facing south (+y), and its ref.
fn with_gun() -> (World, SquadRef) {
    let mut w = prep_world();
    let order = deploy(&w, "at_gun", emplacement(at(40.0, 20.0), at(40.0, 30.0)));
    step(&mut w, &[Command::new(order)]);
    let gun = unit(&w, "at_gun");
    let (id, _) = w
        .forces
        .squads
        .iter()
        .find(|(_, s)| s.unit == gun)
        .expect("placed");
    (w, SquadRef::of(id))
}

fn gun_agent(w: &World, gun: SquadRef) -> crate::forces::Agent {
    let id = w.forces.squads.find(gun).unwrap();
    *w.forces.agents.of_squad(id).next().unwrap().1
}

#[test]
fn an_at_gun_stands_on_its_point_facing_the_way_it_was_dragged() {
    let (w, gun) = with_gun();
    let a = gun_agent(&w, gun);
    assert_eq!(a.pos, at(40.0, 20.0));
    assert!(
        (a.heading - std::f32::consts::FRAC_PI_2).abs() < 1e-4,
        "{}",
        a.heading
    );
    let s = w
        .forces
        .squads
        .get(w.forces.squads.find(gun).unwrap())
        .unwrap();
    assert_eq!(
        s.order,
        SquadOrder::Emplaced {
            at: at(40.0, 20.0),
            toward: at(40.0, 30.0)
        }
    );
    assert_eq!(w.supplies.stock(Side::Defender), 300 - 150);
}

#[test]
fn an_at_gun_is_placed_facing_a_way_and_only_it_is() {
    let mut w = prep_world();
    let cases = [
        (
            "at_gun",
            new_zone(rect(10, 5, 3, 3)),
            "Place the AT gun facing a way",
        ),
        (
            "rifle_squad",
            emplacement(at(40.0, 20.0), at(50.0, 20.0)),
            "Rifle squad isn't placed facing a way",
        ),
        (
            "at_gun",
            emplacement(at(40.0, 20.0), at(40.2, 20.0)),
            "Drag toward where it faces",
        ),
        (
            "at_gun",
            emplacement(at(62.0, 22.0), at(70.0, 22.0)),
            "AT gun can't go there: water",
        ),
        (
            "at_gun",
            emplacement(at(140.0, 20.0), at(150.0, 20.0)),
            "Outside your deployment area",
        ),
    ];
    for (id, to, expected) in cases {
        let order = deploy(&w, id, to);
        assert_eq!(reason(&mut w, order), expected);
    }
}

#[test]
fn every_order_that_would_move_an_at_gun_is_refused_but_it_sells_back() {
    let (mut w, gun) = with_gun();
    let to = at(20.0, 20.0);
    for order in [
        Order::Advance { squad: gun, to },
        Order::Assault { squad: gun, to },
        Order::Send {
            squad: gun,
            to: new_zone(rect(10, 5, 3, 3)),
        },
        Order::DebugMoveSquad { squad: gun, to },
        Order::Relocate {
            squad: gun,
            to,
            approach: crate::forces::ZoneApproach::Advance,
        },
    ] {
        assert_eq!(reason(&mut w, order), "AT gun can't move");
    }
    let budget = w.supplies.stock(Side::Defender);
    assert_eq!(
        rejections(&mut w, &[Command::new(Order::Withdraw { squad: gun })]),
        Vec::<String>::new()
    );
    assert_eq!(w.supplies.stock(Side::Defender), budget + 150);
}

#[test]
fn an_at_gun_is_never_pushed_or_turned_and_never_runs() {
    let (mut w, gun) = with_gun();
    let placed = gun_agent(&w, gun);
    // A rifle squad walks through it, and the gun's crew breaks.
    let rifles = refs(&w)[1];
    assert_eq!(
        rejections(
            &mut w,
            &[Command::new(Order::Advance {
                squad: rifles,
                to: at(40.0, 24.0)
            })]
        ),
        Vec::<String>::new()
    );
    let id = w.forces.squads.find(gun).unwrap();
    w.forces.squads.get_mut(id).unwrap().state = SquadState::Routed {
        since: w.clock,
        to: Rally::Home,
    };
    for _ in 0..20 * 30 {
        step(&mut w, &[]);
    }
    let now = gun_agent(&w, gun);
    assert_eq!(now.pos, placed.pos);
    assert!((now.heading - placed.heading).abs() < 1e-6);
}
