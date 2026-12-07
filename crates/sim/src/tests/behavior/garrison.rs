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
            let sight = &w.content.combat().sight;
            assert!(
                !line_clear(w.map.ground(), sight, west, *p),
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

/// Battles over many seeds, seconds to a minute each: `npm run test:slow` (`test:fast` skips them).
mod slow {
    use super::*;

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
}

#[test]
fn the_house_coming_down_kills_everyone_inside_and_leaves_rubble_no_soldier_enters() {
    let mut w = TestWorld::shipped()
        // No blast: the collapse alone kills.
        .tune(|c| c.combat.demolition.damage = 0.0)
        .map(town())
        .squad(
            "rifle_squad",
            Side::Defender,
            GARRISON,
            &line(146.0, 56.0, 10),
        )
        // Just outside the west wall.
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &[vec2(137.0, 52.0), vec2(137.0, 60.0)],
        )
        .build();
    let [inside, outside] = squads_of(&w, Side::Defender)[..] else {
        unreachable!()
    };
    sit_down(&mut w, inside);
    w.events.demolish.push(Demolish { target: HOUSE });
    step(&mut w, &[]);
    assert!(
        w.forces.squads.get(inside).is_none(),
        "someone inside lived"
    );
    assert_eq!(w.forces.agents.of_squad(outside).count(), 2);
    let rubble = w.map.cell_center(w.map.destructible(HOUSE).area.min);
    assert_eq!(w.map.ground_kind_at(rubble), Some(GroundKind::Rubble));
    let rifles = w.forces.squads.get(outside).unwrap().unit;
    assert!(!w.content.class_of(rifles).passable(GroundKind::Rubble));
    let apc = w.content.unit_id("apc").unwrap();
    assert!(
        w.content.class_of(apc).passable(GroundKind::Rubble),
        "vehicles drive over it"
    );
    let order = Command::new(Order::DebugGarrison {
        squad: crate::forces::SquadRef::of(outside),
        building: HOUSE,
    });
    let events = step(&mut w, &[order]).events;
    assert!(
        events.iter().any(|e| matches!(
            e,
            PresentationEvent::CommandRejected { reason, .. } if reason == "House is destroyed"
        )),
        "{events:?}"
    );
}

#[test]
fn the_walls_shield_the_garrison_from_a_shell() {
    let mut w = TestWorld::shipped()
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
            &[vec2(160.0, 56.0)],
        )
        .build();
    let inside = squads_of(&w, Side::Defender)[0];
    let outside = squads_of(&w, Side::Attacker)[0];
    sit_down(&mut w, inside);
    // A shell over the whole house and the soldier east of it.
    w.events.explosions.push(crate::core::events::Explosion {
        area: crate::core::events::BlastArea::Circle {
            at: vec2(150.0, 56.0),
            radius: 12.0,
        },
        damage: 50.0,
        suppression: 0.8,
        structure_damage: 0.0,
        from: crate::core::events::Blast::Mine { structure: 0 },
    });
    step(&mut w, &[]);
    let shield = w.content.combat().blast_cover(GroundKind::Building);
    for (_, a) in w.forces.agents.of_squad(inside) {
        assert!(
            (a.health - (100.0 - 50.0 * (1.0 - shield))).abs() < 1e-3,
            "{}",
            a.health
        );
    }
    for (_, a) in w.forces.agents.of_squad(outside) {
        assert!((a.health - 50.0).abs() < 1e-3, "{}", a.health);
    }
}
