//! AT teams against armor (plan M11.2, Decision 3): an AT team in position fights the armor
//! that comes, even with infantry around, and armor is still worth its cost against
//! infantry. As with the matchups, the numbers state the intent: when one fails, tune
//! `content/`, not the test.

use crate::combat::Aim;
use crate::core::ids::{AgentId, DestructibleId, SquadId};
use crate::core::math::{Scalar, Vec2, vec2};
use crate::forces::{Side, SquadOrder};
use crate::output::PresentationEvent;
use crate::testing::{TestMap, TestWorld, rect, refresh, step};
use crate::tests::matchups::{alive, line, setup, share, tally};
use crate::world::World;

const TICKS_PER_SECOND: u32 = 20;
const SEEDS: u64 = 40;
const HOUSE: DestructibleId = DestructibleId(0);

fn squads_of(w: &World, side: Side) -> Vec<SquadId> {
    w.forces
        .squads
        .iter()
        .filter(|(_, s)| s.side == side)
        .map(|(id, _)| id)
        .collect()
}

/// `n` vehicles in a north–south line around `(x, y)`, 4 m apart.
#[allow(clippy::cast_precision_loss)]
fn column(x: Scalar, y: Scalar, n: usize) -> Vec<Vec2> {
    (0..n)
        .map(|i| vec2(x, y + (i as Scalar - (n as Scalar - 1.0) / 2.0) * 4.0))
        .collect()
}

#[test]
fn an_at_team_in_a_house_kills_two_armored_cars_driving_past_with_infantry() {
    // A 10 × 10 m house over x = 140–150 m, y = 40–50 m; the cars and a rifle squad
    // assault along y = 65 m from the east edge to the west edge, 15 m past its wall.
    let mut killed = 0;
    for seed in 1..=SEEDS {
        let mut w = TestWorld::shipped()
            .seed(seed)
            .map(TestMap::open(150, 60).building("House", rect(70, 20, 5, 5), 8))
            .squad(
                "at_team",
                Side::Defender,
                SquadOrder::Garrison { building: HOUSE },
                &line(145.0, 36.0, 3),
            )
            .squad(
                "light_armor",
                Side::Attacker,
                SquadOrder::Assault {
                    to: vec2(4.0, 65.0),
                },
                &column(290.0, 65.0, 2),
            )
            .squad(
                "rifle_squad",
                Side::Attacker,
                SquadOrder::Assault {
                    to: vec2(4.0, 72.0),
                },
                &line(296.0, 72.0, 10),
            )
            .build();
        let cars = squads_of(&w, Side::Attacker)[0];
        for _ in 0..90 * TICKS_PER_SECOND {
            step(&mut w, &[]);
            if w.forces.squads.get(cars).is_none() {
                killed += 1;
                break;
            }
        }
    }
    assert!(share(killed) >= 0.9, "{killed} of {SEEDS}");
}

#[test]
fn an_at_team_behind_sandbags_beats_an_armored_car_that_stops_at_the_edge_of_its_sight() {
    // The car drives at the team and stops where it first sees it.
    let mut wins = 0;
    for seed in 1..=SEEDS {
        let mut w = TestWorld::shipped()
            .seed(seed)
            .map(TestMap::open(200, 40))
            .squad(
                "at_team",
                Side::Defender,
                SquadOrder::Hold,
                &line(41.0, 40.0, 3),
            )
            .squad(
                "light_armor",
                Side::Attacker,
                SquadOrder::MoveTo {
                    to: vec2(41.0, 40.0),
                },
                &[vec2(390.0, 40.0)],
            )
            .build();
        crate::tests::prep::place(&mut w, "sandbags", Side::Defender, 20, 18, true);
        refresh(&mut w);
        let car = squads_of(&w, Side::Attacker)[0];
        for _ in 0..180 * TICKS_PER_SECOND {
            step(&mut w, &[]);
            if w.forces.squads.get(car).is_none() || alive(&w, Side::Defender) == 0 {
                break;
            }
        }
        if w.forces.squads.get(car).is_none() {
            wins += 1;
        }
    }
    assert!(share(wins) >= 0.6, "{wins} of {SEEDS}");
}

#[test]
fn an_armored_car_alone_beats_a_rifle_squad_in_the_open() {
    let (wins, _) = tally(
        |seed| {
            let mut w = setup(
                TestMap::open(150, 40),
                "rifle_squad",
                "light_armor",
                90.0,
                seed,
            );
            // One car: the second of the squad leaves.
            let cars = squads_of(&w, Side::Attacker)[0];
            let second = w.forces.agents.of_squad(cars).nth(1).unwrap().0;
            w.forces.agents.remove(second);
            refresh(&mut w);
            w
        },
        180,
    );
    assert!(share(wins[1]) >= 0.8, "{wins:?}");
}

#[test]
fn a_soldier_aimed_at_a_rifleman_switches_to_a_car_that_comes_into_his_line_within_one_reload() {
    let mut switched = 0;
    for seed in 1..=10 {
        // The AT team, behind sandbags, fights three riflemen 110 m east; a car waits far
        // out of sight.
        let mut w = TestWorld::shipped()
            .seed(seed)
            .map(TestMap::open(200, 40))
            .squad(
                "at_team",
                Side::Defender,
                SquadOrder::Hold,
                &line(41.0, 40.0, 3),
            )
            .squad(
                "rifle_squad",
                Side::Attacker,
                SquadOrder::Hold,
                &line(151.0, 40.0, 3),
            )
            .squad(
                "light_armor",
                Side::Attacker,
                SquadOrder::Hold,
                &[vec2(390.0, 40.0)],
            )
            .build();
        crate::tests::prep::place(&mut w, "sandbags", Side::Defender, 20, 18, true);
        refresh(&mut w);
        let [team, _, cars] = [0, 1, 2].map(|i| w.forces.squads.iter().nth(i).unwrap().0);
        let rocket = w.content.weapon_of(w.forces.squads.get(team).unwrap().unit);
        let (interval, aim) = (rocket.interval.0, rocket.aim.0);
        let scan = w.content.combat().scan.0;
        // Until every soldier of the team is aimed at a rifleman.
        let engaged = |w: &World| {
            w.forces
                .agents
                .of_squad(team)
                .all(|(id, _)| matches!(w.combat.aim(id), Some(Aim::Engaging { .. })))
        };
        let mut ready = false;
        for _ in 0..30 * TICKS_PER_SECOND {
            step(&mut w, &[]);
            if engaged(&w) {
                ready = true;
                break;
            }
        }
        assert!(ready, "seed {seed}: the team never took aim");
        // The car drives into view, 105 m from the team, in its line of fire.
        let car: AgentId = w.forces.agents.of_squad(cars).next().unwrap().0;
        let at = vec2(145.0, 52.0);
        {
            let a = w.forces.agents.get_mut(car).unwrap();
            a.pos = at;
            a.prev_pos = at;
        }
        refresh(&mut w);
        // One reload, plus re-aiming and the squad's next look round: after that, every
        // rocket goes at the car while it lives.
        let window = interval + aim + scan;
        let (mut at_car, mut late_at_infantry) = (None, 0);
        for t in 0..window + 10 * TICKS_PER_SECOND {
            if w.forces.squads.get(cars).is_none() {
                break;
            }
            for e in step(&mut w, &[]).events {
                if let PresentationEvent::Shot {
                    side: Side::Defender,
                    to,
                    ..
                } = e
                {
                    if (to - at).length() < 0.5 {
                        at_car.get_or_insert(t);
                    } else if t > window {
                        late_at_infantry += 1;
                    }
                }
            }
        }
        assert_eq!(late_at_infantry, 0, "seed {seed}");
        switched += u32::from(at_car.is_some_and(|t| t <= window));
    }
    assert!(switched >= 8, "{switched} of 10");
}
