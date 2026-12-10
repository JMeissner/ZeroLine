use super::*;
use crate::core::events::{Demolish, EventQueue};
use crate::forces::SquadRef;
use crate::testing::{TestMap, TestWorld, at, rect, step};
use crate::world::World;

const HOUSE: DestructibleId = DestructibleId(0);
const GARRISON: SquadOrder = SquadOrder::Garrison { building: HOUSE };

/// A house over cells (10–13, 10–13), x and y = 20–28 m, capacity 4.
fn town() -> TestMap {
    TestMap::open(30, 30).building("House", rect(10, 10, 4, 4), 4)
}

fn update(w: &mut World) {
    let arrivals = crate::testing::arrivals(w);
    update_agents(
        &mut w.behavior.stances,
        &w.forces,
        &w.rosters,
        &w.combat,
        &w.map,
        &w.content,
        &w.zones,
        &arrivals,
        &crate::behavior::Cadence::every_tick(),
        &w.mission.home,
    );
}

fn stances(w: &World) -> Vec<Stance> {
    w.forces
        .agents
        .iter()
        .map(|(id, _)| w.behavior.stances.get(id))
        .collect()
}

fn seat(seat: u8) -> Stance {
    Stance::Seated {
        building: HOUSE,
        seat,
    }
}

#[test]
fn soldiers_at_a_door_take_the_lowest_free_seats() {
    // Two at doors west of the house, one still 10 m away.
    let mut w = TestWorld::new()
        .map(town())
        .squad(
            "soldier",
            Side::Defender,
            GARRISON,
            &[at(19.0, 21.0), at(19.0, 25.0), at(9.0, 25.0)],
        )
        .build();
    update(&mut w);
    assert_eq!(stances(&w), [seat(0), seat(1), Stance::Free]);
}

#[test]
fn a_building_the_enemy_holds_has_no_seat() {
    let mut w = TestWorld::new()
        .map(town())
        .squad("soldier", Side::Attacker, GARRISON, &[at(29.0, 21.0)])
        .squad("soldier", Side::Defender, GARRISON, &[at(19.0, 21.0)])
        .build();
    update(&mut w);
    assert_eq!(stances(&w), [seat(0), Stance::Free]);
    let occupancy = Occupancy::new(&w.behavior.stances, &w.forces.squads, &w.rosters, &w.map);
    assert_eq!(occupancy.holder(HOUSE), Some(Side::Attacker));
    assert_eq!(occupancy.seats_left(HOUSE, Side::Defender), 0);
    assert_eq!(occupancy.seats_left(HOUSE, Side::Attacker), 3);
}

#[test]
fn a_destroyed_building_frees_everyone_and_a_new_order_does_too() {
    let mut w = TestWorld::new()
        .map(town())
        .squad(
            "soldier",
            Side::Defender,
            GARRISON,
            &[at(19.0, 21.0), at(19.0, 23.0)],
        )
        .squad("soldier", Side::Defender, GARRISON, &[at(29.0, 21.0)])
        .build();
    update(&mut w);
    assert_eq!(stances(&w), [seat(0), seat(1), seat(2)]);
    // The second squad is ordered elsewhere: its soldier leaves his seat.
    let second = w.forces.squads.iter().nth(1).unwrap().0;
    w.forces.squads.get_mut(second).unwrap().order = SquadOrder::Hold;
    update(&mut w);
    assert_eq!(stances(&w)[..2], [seat(0), seat(1)]);
    assert!(!matches!(stances(&w)[2], Stance::Seated { .. }));
    // The house is blown: nobody sits.
    let mut requests = EventQueue::default();
    requests.push(Demolish { target: HOUSE });
    crate::map::demolish(
        &mut w.map,
        &w.content,
        &requests,
        &mut EventQueue::default(),
        &mut EventQueue::default(),
        &mut EventQueue::default(),
        &mut EventQueue::default(),
    );
    update(&mut w);
    assert!(
        stances(&w)
            .iter()
            .all(|s| !matches!(s, Stance::Seated { .. }))
    );
}

#[test]
fn posts_stay_put_while_the_squad_holds_and_vehicles_do_not_search() {
    // Forest east of the soldiers.
    let mut rows = vec!["......TTTT..............".to_owned(); 20];
    rows[0] = "........................".to_owned();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let mut w = TestWorld::new()
        .map(TestMap::rows(&rows))
        .squad(
            "soldier",
            Side::Defender,
            SquadOrder::Hold,
            &[at(7.0, 11.0), at(7.0, 13.0), at(7.0, 15.0)],
        )
        .squad("jeep", Side::Defender, SquadOrder::Hold, &[at(40.0, 20.0)])
        .build();
    update(&mut w);
    let posts = stances(&w);
    for p in &posts[..3] {
        let Stance::Posted { post } = *p else {
            panic!("{p:?}");
        };
        assert_eq!(
            w.map.ground_kind_at(post),
            Some(crate::map::GroundKind::Forest)
        );
    }
    assert_eq!(posts[3], Stance::Free, "vehicles don't search");
    for _ in 0..40 {
        step(&mut w, &[]);
    }
    assert_eq!(stances(&w), posts);
    // Ordered to move: the posts are dropped.
    let first = w.forces.squads.iter().next().unwrap().0;
    let command = crate::orders::Command::new(crate::orders::Order::DebugMoveSquad {
        squad: SquadRef::of(first),
        to: at(40.0, 30.0),
    });
    step(&mut w, &[command]);
    assert!(
        stances(&w)[..3].iter().all(|s| *s == Stance::Free),
        "{:?} {:?}",
        stances(&w),
        w.forces.squads.iter().next().unwrap().1
    );
}

#[test]
fn a_line_of_sandbags_holds_one_soldier_a_cell_whoever_his_squad_and_he_stands_behind_it() {
    // Sandbags along row 10, columns 10–13 (y 20–22 m); home is south of them (y 30 m).
    let soldiers = [at(21.0, 26.0), at(23.0, 26.0), at(25.0, 26.0)];
    let mut w = TestWorld::shipped()
        .map(TestMap::open(30, 30))
        .structure("sandbags", Side::Defender, 10, 10)
        .squad("rifle_squad", Side::Defender, SquadOrder::Hold, &soldiers)
        .squad("rifle_squad", Side::Defender, SquadOrder::Hold, &soldiers)
        .build();
    update(&mut w);
    let posts: Vec<Vec2> = stances(&w)
        .into_iter()
        .map(|s| match s {
            Stance::Posted { post } => post,
            other => panic!("{other:?}"),
        })
        .collect();
    let cells: Vec<Cell> = posts.iter().map(|&p| w.map.cell_at(p).unwrap()).collect();
    let mut distinct = cells.clone();
    distinct.sort();
    distinct.dedup();
    assert_eq!(distinct.len(), cells.len(), "{cells:?}");
    let behind: Vec<&Vec2> = posts
        .iter()
        .filter(|p| w.map.ground_kind_at(**p) == Some(crate::map::GroundKind::Sandbags))
        .collect();
    assert_eq!(behind.len(), 4, "{posts:?}");
    for p in behind {
        assert!((p.y - 21.7).abs() < 1e-4, "{p:?}");
    }
}
