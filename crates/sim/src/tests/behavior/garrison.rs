//! Garrison scenarios: a squad walks into a building, sits at its walls, sees and fires out
//! of them, holds against more men in the open, and steps out onto the rubble when the
//! building is blown.

use super::*;
use crate::behavior::Stance;
use crate::core::events::Demolish;
use crate::core::ids::DestructibleId;
use crate::map::{Ground, GroundKind};
use crate::orders::{Command, Order};
use crate::testing::rect;
use crate::vision::line_clear;

const HOUSE: DestructibleId = DestructibleId(0);

/// An open 300 × 120 m strip with a 12 × 12 m house over x = 140–152 m, y = 50–62 m.
fn town() -> TestMap {
    TestMap::open(150, 60).building("House", rect(70, 25, 6, 6), 12)
}

const GARRISON: SquadOrder = SquadOrder::Garrison { building: HOUSE };

fn seated(w: &World, squad: SquadId) -> Vec<(AgentId, Vec2)> {
    w.forces
        .agents
        .of_squad(squad)
        .filter(|(id, _)| matches!(w.behavior.stances.get(*id), Stance::Seated { .. }))
        .map(|(id, a)| (id, a.pos))
        .collect()
}

fn in_house(w: &World, at: Vec2) -> bool {
    w.map
        .cell_at(at)
        .is_some_and(|c| *w.map.ground().get(c) == Ground::Building(HOUSE))
}

/// Seats every soldier of `squad` in the house at once, as if it had walked in.
fn sit_down(w: &mut World, squad: SquadId) {
    let seats = w.map.seats(HOUSE).to_vec();
    let members: Vec<AgentId> = w.forces.agents.of_squad(squad).map(|(id, _)| id).collect();
    for (seat, id) in members.into_iter().enumerate() {
        let at = w.map.cell_center(seats[seat]);
        let a = w.forces.agents.get_mut(id).unwrap();
        a.pos = at;
        a.prev_pos = at;
        w.behavior.stances.insert_for_test(
            id,
            Stance::Seated {
                building: HOUSE,
                seat: u8::try_from(seat).unwrap(),
            },
        );
    }
    let s = w.forces.squads.get_mut(squad).unwrap();
    s.order = GARRISON;
    s.state = SquadState::Holding;
    refresh(w);
}

#[test]
fn a_squad_walks_in_sits_at_the_walls_and_fires_out_of_them() {
    let mut w = TestWorld::shipped()
        .map(town())
        .squad(
            "rifle_squad",
            Side::Defender,
            GARRISON,
            &line(110.0, 56.0, 10),
        )
        // Far out east, out of sight until it's ordered closer.
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &line(296.0, 56.0, 10),
        )
        .build();
    let defenders = squads_of(&w, Side::Defender)[0];
    let attackers = squads_of(&w, Side::Attacker)[0];
    let mut took = false;
    for _ in 0..30 * TICKS_PER_SECOND {
        for e in step(&mut w, &[]).events {
            took |= matches!(
                e,
                PresentationEvent::Garrisoned {
                    building: HOUSE,
                    ..
                }
            );
        }
    }
    let inside = seated(&w, defenders);
    assert_eq!(inside.len(), 10, "{inside:?}");
    assert!(inside.iter().all(|(_, p)| in_house(&w, *p)), "{inside:?}");
    assert!(took, "no Garrisoned event");
    assert_eq!(
        summaries(&w).get(defenders).map(|s| s.status),
        Some(SquadStatus::Garrisoned)
    );
    // It sees out of every wall.
    for at in [
        vec2(146.0, 30.0),
        vec2(146.0, 82.0),
        vec2(172.0, 56.0),
        vec2(120.0, 56.0),
    ] {
        assert!(w.vision.sees(Side::Defender, at), "{at:?}");
    }
    // Soldiers on the east wall can't be hit from the west: the house is in the way.
    for (_, p) in inside.iter().filter(|(_, p)| p.x > 150.0) {
        for y in [40.0, 56.0, 72.0] {
            let west = vec2(100.0, y);
            let blocks = w.content.combat().sight_blockers();
            assert!(
                !line_clear(w.map.ground(), blocks, west, *p),
                "{p:?} from {west:?}"
            );
        }
    }
    // It fires at an enemy that comes up east of it.
    let order = Command::new(Order::DebugMoveSquad {
        squad: crate::forces::SquadRef::of(attackers),
        to: vec2(240.0, 56.0),
    });
    let mut fired = false;
    for tick in 0..60 * TICKS_PER_SECOND {
        let commands = if tick == 0 {
            vec![order.clone()]
        } else {
            vec![]
        };
        for e in step(&mut w, &commands).events {
            if let PresentationEvent::Shot {
                from,
                side: Side::Defender,
                ..
            } = e
            {
                assert!(in_house(&w, from), "a shot from {from:?}");
                fired = true;
            }
        }
        if fired {
            break;
        }
    }
    assert!(fired, "the garrison never fired");
}

#[test]
fn a_garrison_beats_twice_its_number_in_the_open() {
    let mut wins = 0;
    for seed in 1..=SEEDS {
        let mut w = TestWorld::shipped()
            .seed(seed)
            .map(town())
            .squad(
                "rifle_squad",
                Side::Defender,
                GARRISON,
                &line(146.0, 56.0, 10),
            )
            .squad(
                "rifle_squad",
                Side::Attacker,
                SquadOrder::Hold,
                &line(246.0, 44.0, 10),
            )
            .squad(
                "rifle_squad",
                Side::Attacker,
                SquadOrder::Hold,
                &line(246.0, 68.0, 10),
            )
            .build();
        let defenders = squads_of(&w, Side::Defender)[0];
        sit_down(&mut w, defenders);
        if fight(&mut w, 240) == Some(Side::Defender) {
            wins += 1;
        }
    }
    assert!(share(wins) >= 0.7, "the garrison won {wins} of {SEEDS}");
}

#[test]
fn blowing_the_house_hits_everyone_inside_and_the_survivors_step_out() {
    let mut w = TestWorld::shipped()
        .tune(|c| c.combat.demolition.damage = 50.0)
        .map(town())
        .squad(
            "rifle_squad",
            Side::Defender,
            GARRISON,
            &line(146.0, 56.0, 10),
        )
        .build();
    let defenders = squads_of(&w, Side::Defender)[0];
    sit_down(&mut w, defenders);
    w.events.demolish.push(Demolish { target: HOUSE });
    step(&mut w, &[]);
    let health = w
        .content
        .unit(w.forces.squads.get(defenders).unwrap().unit)
        .health;
    assert!(
        w.forces
            .agents
            .of_squad(defenders)
            .all(|(_, a)| a.health < health),
        "someone inside wasn't hit"
    );
    for _ in 0..5 * TICKS_PER_SECOND {
        step(&mut w, &[]);
    }
    assert_eq!(seated(&w, defenders).len(), 0);
    for (_, a) in w.forces.agents.of_squad(defenders) {
        let kind = w.map.ground_kind_at(a.pos);
        assert!(
            matches!(kind, Some(GroundKind::Rubble | GroundKind::Open)),
            "{:?} on {kind:?}",
            a.pos
        );
    }
}
