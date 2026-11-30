//! `advance` and `assault`, and commands applied for the enemy commander's side.

use super::*;

#[test]
fn advance_and_assault_order_an_own_squad_to_a_point() {
    let mut w = prep_world();
    let [enemy, own] = refs(&w)[..] else {
        unreachable!()
    };
    let advance = |squad, to| Command::new(Order::Advance { squad, to });
    let assault = |squad, to| Command::new(Order::Assault { squad, to });
    assert_eq!(
        rejections(&mut w, &[advance(own, at(40.0, 20.0))]),
        Vec::<String>::new()
    );
    let order = |w: &World, r: SquadRef| {
        w.forces
            .squads
            .get(w.forces.squads.find(r).unwrap())
            .unwrap()
            .order
    };
    assert_eq!(order(&w, own), SquadOrder::MoveTo { to: at(40.0, 20.0) });
    assert_eq!(
        rejections(&mut w, &[assault(own, at(50.0, 20.0))]),
        Vec::<String>::new()
    );
    assert_eq!(order(&w, own), SquadOrder::Assault { to: at(50.0, 20.0) });
    // Not on an enemy squad, not outside the map, not into the pond, in prep not outside the
    // deployment area.
    assert_eq!(
        reason(
            &mut w,
            Order::Advance {
                squad: enemy,
                to: at(40.0, 20.0)
            }
        ),
        "Not your squad"
    );
    assert_eq!(
        reason(
            &mut w,
            Order::Assault {
                squad: own,
                to: at(-1.0, 20.0)
            }
        ),
        "Outside the map"
    );
    assert_eq!(
        reason(
            &mut w,
            Order::Advance {
                squad: own,
                to: at(62.0, 22.0)
            }
        ),
        "Rifle squad can't go there: water"
    );
    assert_eq!(
        reason(
            &mut w,
            Order::Advance {
                squad: own,
                to: at(140.0, 20.0)
            }
        ),
        "Outside your deployment area"
    );
    // In the assault anywhere it can go.
    w.phase = Phase::Assault {
        since: crate::core::clock::Tick(0),
    };
    assert_eq!(
        rejections(&mut w, &[advance(own, at(140.0, 20.0))]),
        Vec::<String>::new()
    );
}

#[test]
fn commands_applied_for_the_attacker_touch_only_the_attackers_squads_and_zones() {
    let mut w = prep_world();
    w.phase = Phase::Assault {
        since: crate::core::clock::Tick(0),
    };
    let [enemy, own] = refs(&w)[..] else {
        unreachable!()
    };
    // A defender zone.
    assert_eq!(
        rejections(
            &mut w,
            &[Command::new(Order::Send {
                squad: own,
                to: new_zone(rect(10, 4, 10, 2))
            })]
        ),
        Vec::<String>::new()
    );
    let defender_zone = ZoneRef::of(w.zones.iter().next().unwrap().0);
    let as_attacker =
        |w: &mut World, order: Order| rejections_as(w, Side::Attacker, &[Command::new(order)]);
    assert_eq!(
        as_attacker(
            &mut w,
            Order::Assault {
                squad: own,
                to: at(40.0, 20.0)
            }
        ),
        ["Not your squad"]
    );
    assert_eq!(
        as_attacker(
            &mut w,
            Order::Send {
                squad: enemy,
                to: Place::Zone {
                    zone: defender_zone
                }
            }
        ),
        ["Not your zone"]
    );
    assert_eq!(
        as_attacker(
            &mut w,
            Order::EraseZone {
                zone: defender_zone
            }
        ),
        ["Not your zone"]
    );
    // Its own squad, into a zone of its own across the river.
    assert_eq!(
        as_attacker(
            &mut w,
            Order::Send {
                squad: enemy,
                to: new_zone(rect(70, 10, 6, 4))
            }
        ),
        Vec::<String>::new()
    );
    assert_eq!(
        as_attacker(
            &mut w,
            Order::Assault {
                squad: enemy,
                to: at(20.0, 20.0)
            }
        ),
        Vec::<String>::new()
    );
    let zones: Vec<Side> = w.zones.iter().map(|(_, z)| z.side).collect();
    assert_eq!(zones, [Side::Defender, Side::Attacker]);
}
