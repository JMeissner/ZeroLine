//! M22 through the full pipeline (its done criterion, in code): an airlifted squad and
//! dropped paratroopers take orders once they're down, what a lift refuses, and the gunship
//! against a squad in the open and against AA.

use super::{cast, point, road, run};
use crate::core::ids::SquadId;
use crate::core::math::{Vec2, vec2};
use crate::forces::{Side, SquadOrder, SquadRef};
use crate::orders::{Command, Order, Target};
use crate::output::PresentationEvent;
use crate::testing::{TestMap, TestWorld, in_parallel, seeds, step};
use crate::world::World;

const SECOND: u32 = 20;

/// `road` with the three abilities, a helipad and an air control post in the north-west
/// corner.
fn field(seed: u64) -> TestWorld {
    TestWorld::shipped()
        .seed(seed)
        .map(road())
        .abilities(
            Side::Defender,
            &["gunship", "airlift", "paratroopers"],
            (0, 60.0, 10),
        )
        .structure("helipad", Side::Defender, 0, 0)
        .structure("air_control_post", Side::Defender, 8, 0)
}

/// `n` places in two ranks round `at`, 2 m apart.
fn ranks(at: Vec2, n: u8) -> Vec<Vec2> {
    (0..n)
        .map(|i| at + vec2(2.0 * f32::from(i / 2), 2.0 * f32::from(i % 2)))
        .collect()
}

fn first(w: &World) -> SquadId {
    w.forces.squads.iter().next().unwrap().0
}

fn lift(w: &World, squad: SquadId, to: Vec2) -> Command {
    let squad = SquadRef::of(squad);
    cast(w, "airlift", Target::Lift { squad, to })
}

fn middle(w: &World, squad: SquadId) -> Option<Vec2> {
    w.rosters.get(squad).map(|r| r.centroid)
}

fn refusal(w: &mut World, command: Command) -> String {
    let events = step(w, &[command]).events;
    let reason = events.into_iter().find_map(|e| match e {
        PresentationEvent::CommandRejected { reason, .. } => Some(reason),
        _ => None,
    });
    reason.expect("it was refused")
}

#[test]
fn an_airlifted_squad_carries_out_the_order_it_got_in_the_air() {
    let mut w = field(1)
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Assault {
                to: vec2(60.0, 60.0),
            },
            &ranks(vec2(30.0, 40.0), 10),
        )
        .build();
    let squad = first(&w);
    let to = vec2(170.0, 40.0);
    // The cast stops it where it is, to wait.
    let command = lift(&w, squad, to);
    run(&mut w, 1, vec![(0, command)]);
    assert_eq!(w.forces.squads.get(squad).unwrap().order, SquadOrder::Hold);
    // Half a second to the pickup, 4 s there: aboard at 8 s, and 2.4 s from the spot.
    run(&mut w, 6 * SECOND, Vec::new());
    assert_eq!(middle(&w, squad), None, "aboard");
    let on = vec2(170.0, 70.0);
    let order = Command::new(Order::Advance {
        squad: SquadRef::of(squad),
        to: on,
    });
    let events = run(&mut w, 8 * SECOND, vec![(0, order)]);
    let landed = events.iter().flat_map(|(_, es)| es).any(
        |e| matches!(e, PresentationEvent::SquadLanded { at, .. } if (*at - to).length() < 1.0),
    );
    assert!(landed);
    assert!((middle(&w, squad).unwrap() - to).length() < 25.0);
    run(&mut w, 30 * SECOND, Vec::new());
    let there = middle(&w, squad).unwrap();
    assert!((there - on).length() < 6.0, "{there:?}");
    assert_eq!(w.forces.agents.of_squad(squad).count(), 10);
}

#[test]
fn paratroopers_gather_where_they_were_sent_and_take_orders() {
    let mut w = field(2).build();
    let at = vec2(140.0, 40.0);
    let drop = cast(&w, "paratroopers", point(at));
    // 1.4 s of flight, 1 s, and 7 s down.
    run(&mut w, 12 * SECOND, vec![(0, drop)]);
    let squad = first(&w);
    assert_eq!(w.forces.agents.of_squad(squad).count(), 10);
    run(&mut w, 25 * SECOND, Vec::new());
    assert!((middle(&w, squad).unwrap() - at).length() < 6.0, "gathered");
    let on = vec2(140.0, 70.0);
    let order = Command::new(Order::Advance {
        squad: SquadRef::of(squad),
        to: on,
    });
    run(&mut w, 30 * SECOND, vec![(0, order)]);
    assert!((middle(&w, squad).unwrap() - on).length() < 6.0);
}

#[test]
fn the_mission_may_name_the_paratroopers() {
    let mut w = field(3).build();
    w.mission.abilities.defender.paratroopers = w.content.unit_id("engineers");
    let drop = cast(&w, "paratroopers", point(vec2(140.0, 40.0)));
    run(&mut w, 12 * SECOND, vec![(0, drop)]);
    let (_, squad) = w.forces.squads.iter().next().unwrap();
    assert_eq!(w.content.unit(squad.unit).id, "engineers");
    assert_eq!(w.forces.agents.len(), 6);
}

#[test]
fn a_lift_refuses_what_it_cannot_fly_with_the_reason() {
    let hold = SquadOrder::Hold;
    let mut w = field(4)
        .squad(
            "rifle_squad",
            Side::Defender,
            hold,
            &ranks(vec2(30.0, 40.0), 10),
        )
        .squad("humvee", Side::Defender, hold, &[vec2(30.0, 60.0)])
        .squad(
            "rifle_squad",
            Side::Attacker,
            hold,
            &ranks(vec2(190.0, 70.0), 2),
        )
        .squad(
            "militia",
            Side::Defender,
            hold,
            &ranks(vec2(40.0, 20.0), 13),
        )
        .build();
    let ids: Vec<SquadId> = w.forces.squads.iter().map(|(id, _)| id).collect();
    let to = vec2(150.0, 40.0);
    let mut refused = |squad, to| {
        let c = lift(&w, squad, to);
        refusal(&mut w, c)
    };
    assert_eq!(refused(ids[1], to), "Humvee can't ride in a helicopter");
    assert_eq!(refused(ids[2], to), "Not your squad");
    assert_eq!(refused(ids[3], to), "Militia doesn't fit: 12 seats");
    assert_eq!(refused(ids[0], vec2(900.0, 40.0)), "Outside the map");
    let pointed = cast(&w, "airlift", point(to));
    assert_eq!(refusal(&mut w, pointed), "Airlift needs a squad and a spot");
    let aimed = lift(&w, ids[0], to);
    let Order::UseAbility { target, .. } = aimed.order else {
        unreachable!()
    };
    let gunship = cast(&w, "gunship", target);
    assert_eq!(refusal(&mut w, gunship), "Gunship needs a point");
    // Nothing was ordered or flown by any of it.
    assert_eq!(w.abilities.strikes().count(), 0);
    let first = lift(&w, ids[0], to);
    let second = lift(&w, ids[0], vec2(100.0, 40.0));
    run(&mut w, 1, vec![(0, first)]);
    assert_eq!(
        refusal(&mut w, second),
        "Rifle squad already has a helicopter"
    );
}

#[test]
fn a_squad_ordered_away_before_the_pickup_stays_and_the_side_is_told() {
    let mut w = field(5)
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &ranks(vec2(30.0, 40.0), 10),
        )
        .build();
    // Far enough in the 4 s the helicopter waits: at a run, by hand.
    let squad = first(&w);
    let command = lift(&w, squad, vec2(170.0, 40.0));
    run(&mut w, SECOND, vec![(0, command)]);
    for (_, a) in w.forces.agents.iter_mut() {
        a.pos += vec2(45.0, 0.0);
    }
    let events = run(&mut w, 10 * SECOND, Vec::new());
    let missed = events
        .iter()
        .flat_map(|(_, es)| es)
        .any(|e| matches!(e, PresentationEvent::LiftMissed { .. }));
    assert!(missed);
    assert_eq!(w.forces.agents.of_squad(squad).count(), 10);
    assert!(w.air.is_empty(), "home");
}

mod slow {
    use super::*;

    /// A rifle squad of the attacker's in the open at (640, 60), 600 m from the helipad and
    /// seen, with `aa` 40 m behind it: how many of it are left after a gunship's visit, and
    /// whether the gunship was lost.
    fn visited(seed: u64, aa: Option<&str>) -> (usize, bool) {
        let hold = SquadOrder::Hold;
        let mut t = TestWorld::shipped()
            .seed(seed)
            .map(TestMap::open(400, 60))
            .abilities(Side::Defender, &["gunship"], (0, 60.0, 10))
            .structure("helipad", Side::Defender, 18, 28)
            .squad(
                "forward_observer",
                Side::Defender,
                hold,
                &[vec2(520.0, 110.0)],
            )
            .squad(
                "rifle_squad",
                Side::Attacker,
                hold,
                &ranks(vec2(635.0, 59.0), 10),
            );
        if let Some(unit) = aa {
            t = t.squad(unit, Side::Attacker, hold, &[vec2(680.0, 60.0)]);
        }
        let mut w = t.build();
        let rifles = w
            .forces
            .squads
            .iter()
            .find(|(_, s)| w.content.unit(s.unit).id == "rifle_squad")
            .unwrap()
            .0;
        let gunship = cast(&w, "gunship", point(vec2(640.0, 60.0)));
        let events = run(&mut w, 50 * SECOND, vec![(0, gunship)]);
        let lost = events
            .iter()
            .flat_map(|(_, es)| es)
            .any(|e| matches!(e, PresentationEvent::AircraftDowned { .. }));
        (w.forces.agents.of_squad(rifles).count(), lost)
    }

    #[test]
    fn a_gunship_breaks_a_squad_in_the_open_and_a_flak_tank_brings_it_down() {
        let free = in_parallel(&seeds(12), |&s| visited(s, None));
        assert!(free.iter().all(|(_, lost)| !lost), "{free:?}");
        let left: usize = free.iter().map(|(n, _)| n).sum();
        assert!(left <= 12 * 5, "{free:?}");
        let guarded = in_parallel(&seeds(12), |&s| visited(s, Some("flak_tank")));
        let lost = guarded.iter().filter(|(_, lost)| *lost).count();
        assert!(lost >= 6, "{guarded:?}");
    }
}
