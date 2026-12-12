//! `recruit`: each refusal in its order, what a squad costs, where it appears, and a gun
//! that's towed to its point.

use super::{rejections, rejections_as, unit};
use crate::behavior::SquadState;
use crate::core::events::Spawn;
use crate::core::ids::SquadId;
use crate::core::math::Vec2;
use crate::forces::{Side, Squad, SquadOrder};
use crate::orders::{Command, Order, Place};
use crate::output::PresentationEvent;
use crate::testing::{TestMap, TestWorld, at, clear, rect, step};
use crate::world::World;

const NONE: [String; 0] = [];

/// 120 × 80 m in the assault, the defender's command post on cells 4–7 × 18–21 (its middle
/// at (12, 40)), an entry on the east edge, and 500 Supplies a side.
fn world() -> World {
    let mut w = TestWorld::shipped()
        .map(TestMap::open(60, 40).entry("East", at(119.0, 40.0)))
        .command_post(4, 18)
        .build();
    for side in Side::BOTH {
        w.supplies.refund(side, 500);
    }
    w
}

fn recruit(w: &World, id: &str, to: Place) -> Command {
    let unit = unit(w, id);
    Command::new(Order::Recruit { unit, to })
}

fn point(x: f32, y: f32) -> Place {
    Place::Point { at: at(x, y) }
}

/// The one reason `command` is refused for, checking nothing was spent or bought.
fn reason(w: &mut World, command: &Command) -> String {
    let (before, deploys) = (w.supplies.clone(), w.events.deploy.len());
    let mut r = rejections(w, std::slice::from_ref(command));
    assert_eq!(r.len(), 1, "{r:?}");
    assert_eq!(w.supplies, before);
    assert_eq!(w.events.deploy.len(), deploys);
    r.remove(0)
}

fn squad_of(w: &World, id: &str) -> (SquadId, Squad) {
    let unit = unit(w, id);
    let mut all = w.forces.squads.iter().filter(|(_, s)| s.unit == unit);
    let (id, s) = all.next().expect("bought");
    (id, *s)
}

#[allow(clippy::cast_precision_loss)] // a squad
fn middle(w: &World, squad: SquadId) -> Vec2 {
    let all = w.forces.agents.of_squad(squad).map(|(_, a)| a.pos);
    let all: Vec<Vec2> = all.collect();
    all.iter().fold(Vec2::ZERO, |s, &p| s + p) * (1.0 / all.len() as f32)
}

fn run(w: &mut World, seconds: u32) {
    for _ in 0..20 * seconds {
        step(w, &[]);
    }
}

#[test]
fn a_squad_bought_in_the_assault_appears_at_the_command_post_and_walks() {
    let mut w = world();
    let buy = recruit(&w, "rifle_squad", point(60.0, 40.0));
    let out = step(&mut w, &[buy]);
    let (id, squad) = squad_of(&w, "rifle_squad");
    let spawned = out.events.iter().find_map(|e| match e {
        PresentationEvent::SquadRecruited { side, at, .. } => Some((*side, *at)),
        _ => None,
    });
    let (side, from) = spawned.expect("announced");
    assert_eq!(side, Side::Defender);
    assert_eq!(from.x, 17.0, "east of the post, toward its target");
    assert_eq!(squad.order, SquadOrder::MoveTo { to: at(60.0, 40.0) });
    assert!((middle(&w, id) - from).length() < 8.0);
    assert_eq!(w.supplies.stock(Side::Defender), 500 - 85);
    assert_eq!(w.supplies.spent(Side::Defender), 85);
    assert_eq!(w.record.counts().bought.defender, 1);
    run(&mut w, 45);
    assert!((middle(&w, id) - at(60.0, 40.0)).length() < 6.0);
}

#[test]
fn it_goes_to_any_place_a_squad_can_be_sent() {
    let mut w = world();
    let area = rect(30, 10, 10, 2);
    let buy = recruit(&w, "mg_team", Place::NewZone { area });
    step(&mut w, &[buy]);
    let (_, mg) = squad_of(&w, "mg_team");
    assert!(matches!(mg.order, SquadOrder::HoldZone { .. }));
    assert_eq!(w.zones.len(), 1);
}

#[test]
fn what_is_for_sale_and_where_it_may_go_are_checked_first() {
    let mut w = world();
    let outside = recruit(&w, "rifle_squad", point(600.0, 40.0));
    assert_eq!(reason(&mut w, &outside), "Outside the map");
    let rifles = unit(&w, "rifle_squad");
    w.mission.units.retain(|&u| u != rifles);
    assert_eq!(reason(&mut w, &outside), "Rifle squad isn't available here");
    assert_eq!(w.zones.len(), 0);
}

#[test]
fn a_limit_a_cooldown_the_cap_and_the_stock_each_refuse() {
    let mut w = world();
    w.mission.unit_limits = vec![(unit(&w, "rifle_squad"), 1)];
    w.mission.supplies.max_squads.defender = 2;
    let there = point(60.0, 40.0);
    let rifles = recruit(&w, "rifle_squad", there);
    assert_eq!(rejections(&mut w, std::slice::from_ref(&rifles)), NONE);
    // Bought this tick, it counts already.
    assert_eq!(reason(&mut w, &rifles), "Rifle squad limit reached (1)");
    step(&mut w, &[]);
    w.mission.unit_limits.clear();
    let why = reason(&mut w, &rifles);
    assert!(why.starts_with("Rifle squad ready in 0:"), "{why}");
    let (mg, at_team) = (recruit(&w, "mg_team", there), recruit(&w, "at_team", there));
    step(&mut w, &[mg]);
    assert_eq!(reason(&mut w, &at_team), "At most 2 squads at once");
    w.mission.supplies.max_squads.defender = 9;
    let stock = w.supplies.stock(Side::Defender);
    w.supplies.pay(Side::Defender, stock - 40).unwrap();
    assert_eq!(
        reason(&mut w, &at_team),
        "Not enough Supplies: needs 110, 40 left"
    );
    clear(&mut w, at(12.0, 40.0));
    assert_eq!(reason(&mut w, &at_team), "No command post");
}

#[test]
fn prep_buys_with_the_budget_and_the_command_post_stays() {
    let mut w = TestWorld::shipped()
        .map(TestMap::open(60, 40))
        .command_post(4, 18)
        .prep(500, rect(0, 0, 60, 40))
        .build();
    let buy = recruit(&w, "rifle_squad", point(60.0, 40.0));
    assert_eq!(reason(&mut w, &buy), "The assault hasn't started");
    let (id, _) = w.map.structures().iter().next().unwrap();
    let sell = Command::new(Order::RemoveStructure {
        structure: crate::map::StructureRef::of(id),
    });
    assert_eq!(reason(&mut w, &sell), "The command post stays");
}

#[test]
fn the_attackers_squads_come_in_at_an_entry() {
    let mut w = world();
    let buy = recruit(&w, "rifle_squad", point(60.0, 40.0));
    assert_eq!(rejections_as(&mut w, Side::Attacker, &[buy]), NONE);
    let bought = *w.events.deploy.iter().next().unwrap();
    assert_eq!(bought.side, Side::Attacker);
    assert_eq!(
        bought.from,
        Spawn::At {
            at: at(119.0, 40.0),
            faces: at(60.0, 40.0)
        }
    );
    assert_eq!(w.supplies.stock(Side::Attacker), 500 - 85);
    assert_eq!(w.supplies.stock(Side::Defender), 500);
}

#[test]
fn a_limit_on_a_unit_holds_in_prep_too() {
    let mut w = TestWorld::shipped()
        .map(TestMap::open(60, 40))
        .prep(1000, rect(0, 0, 60, 40))
        .build();
    let mg = unit(&w, "mg_team");
    w.mission.unit_limits = vec![(mg, 1)];
    let buy = |x| {
        let area = rect(x, 10, 4, 2);
        Command::new(Order::Deploy {
            unit: mg,
            to: Place::NewZone { area },
        })
    };
    assert_eq!(
        rejections(&mut w, &[buy(10), buy(20)]),
        ["MG team limit reached (1)"]
    );
}

#[test]
fn a_gun_bought_in_the_assault_is_towed_to_its_point_and_stays() {
    let mut w = world();
    let (spot, toward) = (at(40.0, 44.0), at(40.0, 10.0));
    let buy = recruit(&w, "at_gun", Place::Emplacement { at: spot, toward });
    step(&mut w, std::slice::from_ref(&buy));
    assert_eq!(reason(&mut w, &buy), "A gun stands there");
    step(&mut w, &[]);
    let (id, squad) = squad_of(&w, "at_gun");
    let def = w.content.unit(squad.unit).clone();
    assert_eq!(squad.state, SquadState::Advancing);
    assert!(squad.towed(&def) && !squad.planted(&def));
    assert!(middle(&w, id).x < 25.0, "it starts at the command post");
    run(&mut w, 40);
    let (_, squad) = squad_of(&w, "at_gun");
    assert!(squad.planted(&def), "{:?}", squad.state);
    let gun = |w: &World| *w.forces.agents.of_squad(id).next().unwrap().1;
    let there = gun(&w);
    assert!((there.pos - spot).length() <= def.radius, "{:?}", there.pos);
    let off = crate::core::math::angle_diff(there.heading, (toward - spot).angle());
    assert!(off.abs() < 1e-3, "{off} rad off the way it was placed");
    run(&mut w, 5);
    assert_eq!(gun(&w).pos, there.pos);
}

#[test]
fn squads_bought_together_dont_appear_on_each_other() {
    let mut w = world();
    let rifles = recruit(&w, "rifle_squad", point(60.0, 40.0));
    let mg = recruit(&w, "mg_team", point(60.0, 40.0));
    step(&mut w, &[rifles, mg]);
    let cell = |a: &crate::forces::Agent| w.map.cell_at(a.prev_pos).unwrap();
    let cells: Vec<_> = w.forces.agents.iter().map(|(_, a)| cell(a)).collect();
    assert_eq!(cells.len(), 14);
    for (i, a) in cells.iter().enumerate() {
        assert!(!cells[i + 1..].contains(a), "two on {a:?}");
    }
}
