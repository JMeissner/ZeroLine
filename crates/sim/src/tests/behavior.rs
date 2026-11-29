//! Behavior and morale scenarios through the full pipeline (M5's done criterion, in code):
//! squads take cover, get pinned, break and stream back, rally, and garrison buildings.
//! As with the matchups, the numbers encode the intent: when one fails, tune `content/`,
//! not the test.
//!
//! Maps are open strips of 2 m cells; the defender's rally point is the middle of the west
//! edge, the attacker's the middle of the east edge.

mod garrison;
mod morale;

use crate::behavior::{SquadState, SquadStatus};
use crate::core::events::Explosion;
use crate::core::ids::{AgentId, SquadId};
use crate::core::math::{Scalar, Vec2, vec2};
use crate::forces::{Side, SquadOrder};
use crate::output::PresentationEvent;
use crate::testing::{TestMap, TestWorld, refresh, step, summaries};
use crate::tests::matchups::{line, standing};
use crate::world::World;

const TICKS_PER_SECOND: u32 = 20;
const SEEDS: u64 = 40;
const MID: Scalar = 40.0;

fn strip() -> TestMap {
    TestMap::open(150, 40)
}

/// The squads of `side`, in store order.
fn squads_of(w: &World, side: Side) -> Vec<SquadId> {
    w.forces
        .squads
        .iter()
        .filter(|(_, s)| s.side == side)
        .map(|(id, _)| id)
        .collect()
}

fn centroid(w: &World, squad: SquadId) -> Option<Vec2> {
    w.rosters.get(squad).map(|r| r.centroid)
}

fn state(w: &World, squad: SquadId) -> Option<SquadState> {
    w.forces.squads.get(squad).map(|s| s.state)
}

fn set(w: &mut World, squad: SquadId, morale: Scalar, state: SquadState) {
    let s = w.forces.squads.get_mut(squad).unwrap();
    s.morale = morale;
    s.state = state;
    refresh(w);
}

/// Steps until one side has no squad standing (all dead or routed), or `seconds` pass.
/// Returns which side still stands, if only one does.
fn fight(w: &mut World, seconds: u32) -> Option<Side> {
    for _ in 0..seconds * TICKS_PER_SECOND {
        step(w, &[]);
        let up = Side::BOTH.map(|s| standing(w, s));
        match up {
            [true, false] => return Some(Side::Defender),
            [false, true] => return Some(Side::Attacker),
            [false, false] => return None,
            [true, true] => {}
        }
    }
    None
}

#[allow(clippy::cast_precision_loss)]
fn share(n: u32) -> Scalar {
    n as Scalar / SEEDS as Scalar
}

#[test]
fn suppression_decides_a_fight() {
    // Ten riflemen (attackers) against seven at 100 m; then the same with an MG team 20 m
    // behind the seven whose bullets only suppress.
    let battle = |seed: u64, mg: bool| {
        let mut t = TestWorld::shipped()
            .seed(seed)
            .map(strip())
            .tune(|c| {
                let mg = c.weapons.iter_mut().find(|w| w.id == "mg").unwrap();
                mg.damage = 0.001;
            })
            .squad(
                "rifle_squad",
                Side::Defender,
                SquadOrder::Hold,
                &line(40.0, MID, 7),
            )
            .squad(
                "rifle_squad",
                Side::Attacker,
                SquadOrder::Hold,
                &line(140.0, MID, 10),
            );
        if mg {
            t = t.squad(
                "mg_team",
                Side::Defender,
                SquadOrder::Hold,
                &line(20.0, MID, 4),
            );
        }
        fight(&mut t.build(), 240)
    };
    let tens = |mg| -> u32 {
        (1..=SEEDS)
            .map(|seed| u32::from(battle(seed, mg) == Some(Side::Attacker)))
            .sum()
    };
    let alone = tens(false);
    assert!(share(alone) >= 0.8, "without the MG the ten won {alone}");
    let suppressed = tens(true);
    assert!(
        share(suppressed) <= 0.3,
        "with the MG the ten won {suppressed}"
    );
}

#[test]
fn a_squad_under_fire_takes_cover_in_a_wood_nearby() {
    // Forest over x = 20–28 m; the defenders stand 6 m east of it, the attackers 100 m away.
    let row = format!("{}{}{}", ".".repeat(10), "T".repeat(4), ".".repeat(136));
    let mut w = TestWorld::shipped()
        .map(TestMap::rows(&vec![row.as_str(); 40]))
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &line(34.0, MID, 10),
        )
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &line(134.0, MID, 10),
        )
        .build();
    let defenders = squads_of(&w, Side::Defender)[0];
    for _ in 0..10 * TICKS_PER_SECOND {
        step(&mut w, &[]);
    }
    let soldiers: Vec<Vec2> = w
        .forces
        .agents
        .of_squad(defenders)
        .map(|(_, a)| a.pos)
        .collect();
    let in_forest = soldiers
        .iter()
        .filter(|p| w.map.ground_kind_at(**p) == Some(crate::map::GroundKind::Forest))
        .count();
    assert!(
        in_forest * 10 >= soldiers.len() * 8,
        "{in_forest} of {} in the forest: {soldiers:?}",
        soldiers.len()
    );
}

#[test]
fn machine_guns_pin_a_squad_and_pinned_soldiers_hold_fire() {
    let mut w = TestWorld::shipped()
        .map(strip())
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &line(40.0, MID, 10),
        )
        .squad(
            "mg_team",
            Side::Attacker,
            SquadOrder::Hold,
            &line(160.0, MID - 10.0, 4),
        )
        .squad(
            "mg_team",
            Side::Attacker,
            SquadOrder::Hold,
            &line(160.0, MID + 10.0, 4),
        )
        .build();
    let rifles = squads_of(&w, Side::Defender)[0];
    let pinned_at = w.content.combat().suppression.pinned;
    let mut shown_pinned = false;
    let mut shots_while_pinned = 0;
    for _ in 0..10 * TICKS_PER_SECOND {
        // Who is pinned as the tick starts (suppression is written after firing).
        let pinned: Vec<(AgentId, Vec2)> = w
            .forces
            .agents
            .of_squad(rifles)
            .filter(|(_, a)| a.suppression >= pinned_at)
            .map(|(id, a)| (id, a.pos))
            .collect();
        for e in step(&mut w, &[]).events {
            if let PresentationEvent::Shot {
                from,
                side: Side::Defender,
                ..
            } = e
                && pinned.iter().any(|(_, p)| *p == from)
            {
                shots_while_pinned += 1;
            }
        }
        if summaries(&w).get(rifles).map(|s| s.status) == Some(SquadStatus::Pinned) {
            shown_pinned = true;
        }
    }
    assert!(shown_pinned, "the squad never showed pinned");
    assert_eq!(shots_while_pinned, 0);
}

#[test]
fn an_advance_stops_on_contact_and_an_assault_does_not() {
    let world = |order: SquadOrder| {
        TestWorld::shipped()
            .map(strip())
            .squad(
                "rifle_squad",
                Side::Defender,
                SquadOrder::Hold,
                &line(40.0, MID, 10),
            )
            .squad("rifle_squad", Side::Attacker, order, &line(150.0, MID, 10))
            .build()
    };
    // The advance: first contact, then a stop within 3 s, and fire.
    let mut w = world(SquadOrder::MoveTo {
        to: vec2(60.0, MID),
    });
    let attackers = squads_of(&w, Side::Attacker)[0];
    let mut contact = None;
    let mut stopped = None;
    let mut fired = false;
    for tick in 0..60 * TICKS_PER_SECOND {
        let out = step(&mut w, &[]);
        fired |= out.events.iter().any(|e| {
            matches!(
                e,
                PresentationEvent::Shot {
                    side: Side::Attacker,
                    ..
                }
            )
        });
        let engaged =
            w.forces.agents.of_squad(attackers).any(|(id, _)| {
                matches!(w.combat.aim(id), Some(crate::combat::Aim::Engaging { .. }))
            });
        if contact.is_none() && engaged {
            contact = Some(tick);
        }
        if stopped.is_none() && matches!(state(&w, attackers), Some(SquadState::InContact { .. })) {
            stopped = Some(tick);
        }
        if stopped.is_some() && fired {
            break;
        }
    }
    let (contact, stopped) = (
        contact.expect("no contact"),
        stopped.expect("never stopped"),
    );
    assert!(
        stopped <= contact + 3 * TICKS_PER_SECOND,
        "{contact} {stopped}"
    );
    assert!(fired);

    // The assault, 20 m on under fire: never stops for contact, and gets there (or dies on
    // the way).
    let to = vec2(130.0, MID);
    let mut w = world(SquadOrder::Assault { to });
    let attackers = squads_of(&w, Side::Attacker)[0];
    let mut closest = Scalar::INFINITY;
    for _ in 0..90 * TICKS_PER_SECOND {
        step(&mut w, &[]);
        let Some(s) = state(&w, attackers) else {
            break; // dead
        };
        assert!(!matches!(s, SquadState::InContact { .. }));
        if s.shaken() || s == SquadState::Holding {
            break;
        }
        if let Some(c) = centroid(&w, attackers) {
            closest = closest.min((c - to).length());
        }
    }
    assert!(closest < 5.0, "the assault got no closer than {closest} m");
}
