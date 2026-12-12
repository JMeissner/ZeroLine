//! A mission's limits: the player may have at most so many of a structure, built or a site,
//! whether bought in prep, laid out by engineers in the assault or placed by the mission.

use super::{build, prep_world, reason, rejections, structure};
use crate::forces::{Side, SquadOrder, SquadRef};
use crate::map::StructureRef;
use crate::orders::{Command, Layout, Order};
use crate::testing::{TestMap, TestWorld, at, step};
use crate::world::World;

/// The prep world with a budget for three guns and at most two of them.
fn limited() -> World {
    let mut w = prep_world();
    w.supplies.refund(Side::Defender, 1000);
    let gun = structure(&w, "artillery_gun");
    w.mission.limits = vec![(gun, 2)];
    w
}

fn guns(w: &World) -> usize {
    let gun = structure(w, "artillery_gun");
    w.map
        .structures()
        .iter()
        .filter(|(_, s)| s.def == gun)
        .count()
}

#[test]
fn prep_refuses_one_more_than_the_limit_and_selling_back_frees_one() {
    let mut w = limited();
    let first = build(&w, "artillery_gun", 2, 2);
    let second = build(&w, "artillery_gun", 10, 2);
    step(&mut w, &[Command::new(first), Command::new(second)]);
    assert_eq!(guns(&w), 2);
    let budget = w.supplies.stock(Side::Defender);
    let third = build(&w, "artillery_gun", 20, 2);
    assert_eq!(
        reason(&mut w, third.clone()),
        "Artillery gun limit reached (2)"
    );
    assert_eq!(w.supplies.stock(Side::Defender), budget);
    // Other structures aren't limited.
    let post = build(&w, "drone_station", 30, 2);
    assert_eq!(rejections(&mut w, &[Command::new(post)]), [] as [String; 0]);
    // Selling one back in the same tick makes room.
    let (sid, _) = w
        .map
        .structures()
        .iter()
        .find(|(_, s)| s.def == structure(&w, "artillery_gun"))
        .unwrap();
    let sell = Order::RemoveStructure {
        structure: StructureRef::of(sid),
    };
    step(&mut w, &[Command::new(sell), Command::new(third)]);
    assert_eq!(guns(&w), 2);
}

#[test]
fn two_bought_in_one_tick_count_against_the_limit() {
    let mut w = limited();
    let orders: Vec<Command> = [2, 10, 20]
        .into_iter()
        .map(|x| Command::new(build(&w, "artillery_gun", x, 2)))
        .collect();
    let out = step(&mut w, &orders);
    let refused: Vec<_> = out
        .events
        .iter()
        .filter(|e| matches!(e, crate::output::PresentationEvent::CommandRejected { .. }))
        .collect();
    assert_eq!(refused.len(), 1);
    assert_eq!(guns(&w), 2);
}

#[test]
fn engineers_cant_lay_out_more_than_the_limit_and_the_missions_own_count() {
    // 80 × 40 m, all the defender's, in the assault; one gun the mission placed.
    let mut w = TestWorld::shipped()
        .map(TestMap::open(40, 20))
        .structure("artillery_gun", Side::Defender, 2, 2)
        .squad(
            "engineers",
            Side::Defender,
            SquadOrder::Hold,
            &[at(40.0, 20.0), at(41.0, 20.0), at(42.0, 20.0)],
        )
        .build();
    let gun = structure(&w, "artillery_gun");
    w.mission.limits = vec![(gun, 2)];
    let squad = SquadRef::of(w.forces.squads.iter().next().unwrap().0);
    let lay = |x| {
        Command::new(Order::Construct {
            squad,
            structure: gun,
            layout: Layout::Piece {
                at: crate::core::grid::Cell { x, y: 10 },
                turned: false,
            },
        })
    };
    assert_eq!(rejections(&mut w, &[lay(10)]), [] as [String; 0]);
    step(&mut w, &[]);
    assert_eq!(guns(&w), 2, "the placed gun and a site");
    assert_eq!(
        rejections(&mut w, &[lay(20)]),
        ["Artillery gun limit reached (2)"]
    );
}
