//! `relocate`: a squad that holds a zone goes to a point, and its zone with it.

use super::*;
use crate::behavior::SquadState;
use crate::forces::ZoneApproach;

/// The prep world, with the defender's rifle squad holding a zone at `area`.
fn holding(area: CellArea) -> (World, SquadRef, ZoneRef) {
    let mut w = prep_world();
    let own = refs(&w)[1];
    let send = Order::Send {
        squad: own,
        to: new_zone(area),
    };
    assert_eq!(rejections(&mut w, &[Command::new(send)]), [] as [String; 0]);
    let (zone, _) = w.zones.iter().next().unwrap();
    (w, own, ZoneRef::of(zone))
}

fn relocate(squad: SquadRef, to: Vec2, approach: ZoneApproach) -> Order {
    Order::Relocate {
        squad,
        to,
        approach,
    }
}

fn order_of(w: &World, r: SquadRef) -> SquadOrder {
    w.forces
        .squads
        .get(w.forces.squads.find(r).unwrap())
        .unwrap()
        .order
}

fn area_of(w: &World, zone: ZoneRef) -> CellArea {
    w.zones.lookup(zone).unwrap().1.area
}

fn assault(w: &mut World) {
    step(w, &[Command::new(Order::StartAssault)]);
    assert!(matches!(w.phase, Phase::Assault { .. }));
}

#[test]
fn the_only_holders_zone_moves_and_keeps_its_ref() {
    let (mut w, own, zone) = holding(rect(10, 10, 5, 2));
    // Cell (50, 10): the 5 × 2 zone centered on it.
    let to = relocate(own, at(101.0, 21.0), ZoneApproach::Advance);
    assert_eq!(rejections(&mut w, &[Command::new(to)]), [] as [String; 0]);
    assert_eq!(w.zones.len(), 1);
    assert_eq!(area_of(&w, zone), rect(48, 9, 5, 2));
    assert_eq!(order_of(&w, own), SquadOrder::hold_zone(zone));
}

#[test]
fn a_squad_sharing_a_zone_gets_its_own_the_size_of_its_share() {
    let (mut w, own, zone) = holding(rect(10, 10, 3, 2));
    w.supplies = crate::supplies::Supplies::new(crate::forces::PerSide {
        defender: 1000,
        attacker: 0,
    });
    let mg = deploy(&w, "mg_team", Place::Zone { zone });
    let out = step(&mut w, &[Command::new(mg)]);
    assert!(out.events.is_empty(), "{:?}", out.events);
    let mg = *refs(&w).last().unwrap();
    // 3 cells for 10 + 4 soldiers: the rifles' share is 2 cells, the MG's 1, which grows
    // to the least side (4 m, 2 cells).
    let to = relocate(mg, at(101.0, 21.0), ZoneApproach::Advance);
    assert_eq!(rejections(&mut w, &[Command::new(to)]), [] as [String; 0]);
    assert_eq!(w.zones.len(), 2);
    assert_eq!(area_of(&w, zone), rect(10, 10, 3, 2));
    assert_eq!(order_of(&w, own), SquadOrder::hold_zone(zone));
    let Some(new) = order_of(&w, mg).zone() else {
        panic!("the MG holds a zone")
    };
    assert_ne!(new, zone);
    assert_eq!(area_of(&w, new), rect(49, 9, 2, 2));
}

#[test]
fn a_point_in_a_building_or_another_zone_is_for_send() {
    let (mut w, own, _) = holding(rect(10, 10, 5, 2));
    let [enemy, _] = refs(&w)[..] else {
        unreachable!()
    };
    w.zones.insert(Zone {
        side: Side::Defender,
        area: rect(30, 2, 4, 2),
    });
    let reason_for =
        |w: &mut World, squad, to| reason(w, relocate(squad, to, ZoneApproach::Advance));
    // The shed is at cells (5, 3)–(6, 4).
    assert_eq!(reason_for(&mut w, own, at(11.0, 7.0)), "Inside a building");
    assert_eq!(
        reason_for(&mut w, own, at(62.0, 5.0)),
        "Inside another zone"
    );
    assert_eq!(
        reason_for(&mut w, own, at(62.0, 22.0)),
        "Rifle squad can't go there: water"
    );
    assert_eq!(reason_for(&mut w, enemy, at(40.0, 20.0)), "Not your squad");
    // Inside its own zone is fine: the zone moves a little.
    let near = relocate(own, at(25.0, 21.0), ZoneApproach::Advance);
    assert_eq!(rejections(&mut w, &[Command::new(near)]), [] as [String; 0]);
    // A squad without a zone.
    let advance = Order::Advance {
        squad: own,
        to: at(40.0, 20.0),
    };
    assert_eq!(
        rejections(&mut w, &[Command::new(advance)]),
        [] as [String; 0]
    );
    assert_eq!(
        reason_for(&mut w, own, at(40.0, 20.0)),
        "Not holding a zone"
    );
}

#[test]
fn at_the_map_edge_the_zone_moves_inside() {
    let (mut w, own, zone) = holding(rect(10, 10, 5, 2));
    assault(&mut w);
    let corner = relocate(own, at(1.0, 1.0), ZoneApproach::Advance);
    assert_eq!(
        rejections(&mut w, &[Command::new(corner)]),
        [] as [String; 0]
    );
    assert_eq!(area_of(&w, zone), rect(0, 0, 5, 2));
    // In the assault, across the river too: 80 × 20 cells.
    let far = relocate(own, at(159.0, 39.0), ZoneApproach::Advance);
    assert_eq!(rejections(&mut w, &[Command::new(far)]), [] as [String; 0]);
    assert_eq!(area_of(&w, zone), rect(75, 18, 5, 2));
}

#[test]
fn in_prep_the_zone_must_stay_in_the_deployment_area() {
    let (mut w, own, zone) = holding(rect(10, 10, 5, 2));
    // Cell 64 is the area's last column; the zone would reach 66.
    let edge = relocate(own, at(129.0, 21.0), ZoneApproach::Advance);
    assert_eq!(reason(&mut w, edge), "Outside your deployment area");
    assert_eq!(area_of(&w, zone), rect(10, 10, 5, 2));
}

#[test]
fn an_assault_goes_through_fire_to_the_zone_then_holds_it() {
    let (mut w, own, zone) = holding(rect(10, 10, 5, 2));
    assault(&mut w);
    let to = relocate(own, at(101.0, 21.0), ZoneApproach::Assault);
    step(&mut w, &[Command::new(to)]);
    assert_eq!(
        order_of(&w, own),
        SquadOrder::HoldZone {
            zone,
            approach: ZoneApproach::Assault
        }
    );
    let state = |w: &World| {
        w.forces
            .squads
            .get(w.forces.squads.find(own).unwrap())
            .unwrap()
            .state
    };
    assert_eq!(state(&w), SquadState::Assaulting);
}

#[test]
fn advance_on_a_zone_holder_still_leaves_the_zone() {
    let (mut w, own, zone) = holding(rect(10, 10, 5, 2));
    let advance = Order::Advance {
        squad: own,
        to: at(101.0, 21.0),
    };
    assert_eq!(
        rejections(&mut w, &[Command::new(advance)]),
        [] as [String; 0]
    );
    assert_eq!(
        order_of(&w, own),
        SquadOrder::MoveTo {
            to: at(101.0, 21.0)
        }
    );
    assert_eq!(area_of(&w, zone), rect(10, 10, 5, 2));
}
