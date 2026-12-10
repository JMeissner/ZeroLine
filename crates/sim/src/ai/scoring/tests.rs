//! Candidates, staging places, scores and the pick, on the two-axis map through the view.

use super::*;
use crate::ai::{Ledger, Picture};
use crate::content::Targeting;
use crate::core::clock::{Duration, Tick};
use crate::core::ids::DestructibleId;
use crate::forces::{Side, SquadOrder};
use crate::orders::{Command, Order};
use crate::territory::Control;
use crate::testing::{TestWorld, at, commander_reads, shipped_content, step, two_axis};
use crate::world::World;

const REAR: SectorId = SectorId(0);
const NORTH: SectorId = SectorId(1);
const SOUTH: SectorId = SectorId(3);

/// *Steamroller*'s targeting, remembering for 60 s.
fn targeting() -> Targeting {
    let content = shipped_content();
    let mut t = content
        .doctrine(content.doctrine_id("steamroller").unwrap())
        .target;
    t.memory = Duration(1200);
    t
}

/// Scores with `picture` and nothing suffered.
fn scored(view: &CommanderView<'_>, picture: &Picture, current: Option<SectorId>) -> Vec<Scores> {
    let ledger = Ledger::new(5, shipped_content().abilities().count());
    let weighing = Weighing {
        picture,
        ledger: &ledger,
        targeting: targeting(),
    };
    score(view, weighing, current)
}

fn world(south: char) -> World {
    TestWorld::shipped()
        .map(two_axis(south))
        .attacker_holds(&['E', 'F'])
        .doctrine("steamroller")
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &[at(340.0, 200.0), at(342.0, 200.0)],
        )
        .build()
}

fn foot(w: &World) -> MovementClassId {
    w.content
        .unit(w.content.unit_id("rifle_squad").unwrap())
        .movement
}

fn vehicle(w: &World) -> MovementClassId {
    w.content.unit(w.content.unit_id("apc").unwrap()).movement
}

#[test]
fn candidates_are_enemy_sectors_across_a_crossable_border() {
    let mut w = world('=');
    assert_eq!(candidates(&commander_reads(&w).view()), [NORTH, SOUTH]);
    // Blow the north bridge: West north is cut off.
    let blow = Command::new(Order::DebugDemolish {
        target: DestructibleId(0),
    });
    step(&mut w, &[blow]);
    assert_eq!(candidates(&commander_reads(&w).view()), [SOUTH]);
}

#[test]
fn the_ford_counts_for_foot_not_for_armor() {
    let w = world('f');
    let reads = commander_reads(&w);
    let view = reads.view();
    assert_eq!(candidates(&view), [NORTH, SOUTH]);
    assert!(reaches(&view, foot(&w), SOUTH));
    assert!(!reaches(&view, vehicle(&w), SOUTH));
    assert!(reaches(&view, vehicle(&w), NORTH));
}

#[test]
fn the_staging_place_is_the_authored_point_or_a_taken_sectors_rally_point() {
    let mut w = world('=');
    let view_staging = |w: &World, s| staging_place(&commander_reads(w).view(), s);
    assert_eq!(view_staging(&w, NORTH), Some(at(324.0, 50.0)));
    assert_eq!(view_staging(&w, SOUTH), Some(at(324.0, 350.0)));
    assert_eq!(view_staging(&w, REAR), None);
    let taken = Control {
        holder: Side::Attacker,
        since: Tick(0),
        capture: 0.0,
    };
    w.territory.set(NORTH, taken, 0.0);
    assert_eq!(view_staging(&w, REAR), Some(w.map.rally_point(NORTH)));
    // West south: from East south's point or West north's rally point, the nearer.
    let rally = w.map.rally_point(NORTH);
    let goal = w.map.rally_point(SOUTH);
    let expected = if (rally - goal).length() < (at(324.0, 350.0) - goal).length() {
        rally
    } else {
        at(324.0, 350.0)
    };
    assert_eq!(view_staging(&w, SOUTH), Some(expected));
}

#[test]
fn with_no_picture_depth_decides() {
    // The defender's home in West north: the direct road to the objective.
    let w = TestWorld::shipped()
        .map(two_axis('='))
        .attacker_holds(&['E', 'F'])
        .home(Side::Defender, at(150.0, 50.0))
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &[at(340.0, 200.0)],
        )
        .build();
    let reads = commander_reads(&w);
    let view = reads.view();
    let scores = scored(&view, &Picture::new(5), None);
    let [north, south] = scores[..] else {
        panic!("{scores:?}")
    };
    assert_eq!((north.sector, south.sector), (NORTH, SOUTH));
    assert!((north.weakness - 1.0).abs() < 1e-6 && (south.weakness - 1.0).abs() < 1e-6);
    assert!(north.depth > south.depth);
    assert!(
        (north.reach - south.reach).abs() < 1e-3,
        "the entry is between them"
    );
    assert!(north.total > south.total);
}

#[test]
fn a_remembered_garrison_lowers_weakness_and_the_current_target_persists() {
    // An attacker squad on the east bank sees a defender squad in West north.
    let w = TestWorld::shipped()
        .map(two_axis('='))
        .attacker_holds(&['E', 'F'])
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &[at(230.0, 50.0)],
        )
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &[
                at(170.0, 46.0),
                at(170.0, 50.0),
                at(170.0, 54.0),
                at(170.0, 58.0),
            ],
        )
        .build();
    let reads = commander_reads(&w);
    let view = reads.view();
    let mut picture = Picture::new(5);
    picture.update(&view);
    assert_eq!(picture.remembered(NORTH, w.clock, Duration(1200)), 4);
    let scores = scored(&view, &picture, Some(SOUTH));
    let [north, south] = scores[..] else {
        panic!("{scores:?}")
    };
    assert!(north.weakness.abs() < 1e-6, "{north:?}");
    // Half of what's next door counts.
    assert!((south.weakness - 0.5).abs() < 1e-6, "{south:?}");
    assert!((south.persistence - 1.0).abs() < 1e-6 && north.persistence.abs() < 1e-6);
}

#[test]
fn scores_within_the_tie_of_the_best_are_picked_by_the_rng_and_outside_it_never() {
    let s = |sector: u16, total: Scalar| Scores {
        sector: SectorId(sector),
        weakness: 0.0,
        depth: 0.0,
        reach: 0.0,
        persistence: 0.0,
        armor_safety: 0.0,
        fresh: 0.0,
        total,
    };
    let picks = |scores: &[Scores]| -> Vec<SectorId> {
        (0..40)
            .map(|seed| pick(scores, 0.05, &mut Rng::new(seed, 7)).unwrap())
            .collect()
    };
    let close = picks(&[s(1, 1.0), s(3, 1.03), s(4, 0.2), s(5, 0.99)]);
    for sector in [1, 3, 5] {
        assert!(close.contains(&SectorId(sector)), "{sector}");
    }
    assert!(!close.contains(&SectorId(4)));
    let apart = picks(&[s(1, 1.0), s(3, 1.06)]);
    assert!(apart.iter().all(|&p| p == SectorId(3)));
    // Equal and alone.
    assert_eq!(
        pick(&[s(4, 0.5)], 0.05, &mut Rng::new(1, 1)),
        Some(SectorId(4))
    );
    assert_eq!(pick(&[], 0.05, &mut Rng::new(1, 1)), None);
    assert_eq!(
        pick(&[s(4, 0.5), s(1, 0.5)], 0.0, &mut Rng::new(1, 1)),
        Some(SectorId(1))
    );
}

#[test]
fn armor_keeps_out_of_the_way_of_the_anti_tank_weapons_it_saw() {
    // An AT team in West north, seen from the east bank; a tank and a rifle squad there.
    let w = |attacker: &str| {
        TestWorld::shipped()
            .map(two_axis('='))
            .attacker_holds(&['E', 'F'])
            .squad(
                attacker,
                Side::Attacker,
                SquadOrder::Hold,
                &[at(230.0, 50.0)],
            )
            .squad(
                "at_team",
                Side::Defender,
                SquadOrder::Hold,
                &[at(170.0, 46.0), at(170.0, 50.0), at(170.0, 54.0)],
            )
            .build()
    };
    let weigh = |w: &World| {
        let reads = commander_reads(w);
        let view = reads.view();
        let mut picture = Picture::new(5);
        picture.update(&view);
        assert_eq!(
            picture.remembered_role(NORTH, crate::ai::Role::AntiTank, w.clock, Duration(1200)),
            3
        );
        let ledger = Ledger::new(5, w.content.abilities().count());
        let mut targeting = targeting();
        targeting.weights = crate::content::WeightsDef {
            weakness: 0.0,
            depth: 0.0,
            reach: 0.0,
            persistence: 0.0,
            armor_safety: 1.0,
            fresh: 0.0,
        };
        let weighing = Weighing {
            picture: &picture,
            ledger: &ledger,
            targeting,
        };
        score(&view, weighing, None)
    };
    let tank = weigh(&w("tank"));
    let [north, south] = tank[..] else {
        panic!("{tank:?}")
    };
    assert!(north.armor_safety.abs() < 1e-6, "{north:?}");
    // Half of what's next door counts.
    assert!((south.armor_safety - 0.5).abs() < 1e-6, "{south:?}");
    assert!(south.total > north.total);
    // Infantry doesn't care.
    let rifles = weigh(&w("rifle_squad"));
    assert!(rifles.iter().all(|s| s.total.abs() < 1e-6), "{rifles:?}");
}

#[test]
fn it_keeps_away_from_where_it_lost_most() {
    // An attacker squad stands in West north and loses three soldiers there.
    let soldiers: Vec<_> = [0.0, 3.0, 6.0, 9.0, 12.0, 15.0]
        .map(|y| at(170.0, 40.0 + y))
        .to_vec();
    let mut w = TestWorld::shipped()
        .map(two_axis('='))
        .attacker_holds(&['E', 'F'])
        .squad("rifle_squad", Side::Attacker, SquadOrder::Hold, &soldiers)
        .build();
    let mut ledger = Ledger::new(5, w.content.abilities().count());
    ledger.update(&commander_reads(&w).view());
    let id = w.forces.squads.iter().next().map(|(id, _)| id).unwrap();
    let fallen: Vec<_> = w.rosters.get(id).unwrap().members[..3].to_vec();
    for a in fallen {
        w.forces.agents.remove(a);
    }
    crate::testing::refresh(&mut w);
    let reads = commander_reads(&w);
    let view = reads.view();
    ledger.update(&view);
    assert_eq!(ledger.lost(NORTH), 3);
    let mut targeting = targeting();
    targeting.weights.fresh = 2.0;
    let picture = Picture::new(5);
    let weighing = Weighing {
        picture: &picture,
        ledger: &ledger,
        targeting,
    };
    let scores = score(&view, weighing, None);
    let north = scores.iter().find(|s| s.sector == NORTH).expect("north");
    let south = scores.iter().find(|s| s.sector == SOUTH).expect("south");
    assert!(north.fresh.abs() < 1e-6 && (south.fresh - 1.0).abs() < 1e-6);
}
