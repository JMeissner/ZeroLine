use super::*;
use crate::forces::{SquadOrder, SquadRef};
use crate::testing::{TestMap, TestWorld, at, rect};
use crate::world::World;

const A: SectorId = SectorId(0);
const B: SectorId = SectorId(1);
const SQUAD: SquadRef = SquadRef {
    index: 1,
    version: 1,
};

/// 40 × 8 m: sector A (the defender's) west of x = 20 m, B (the attacker's) east, a bridge.
fn world() -> World {
    TestWorld::shipped()
        .map(
            TestMap::rows(&["........~~.........."; 4])
                .sectors(&["AAAAAAAAAABBBBBBBBBB"; 4])
                .bridge("Bridge", rect(7, 1, 4, 1)),
        )
        .attacker_holds(&['B'])
        .waves(60.0, &[&[("rifle_squad", 2, SquadOrder::Hold)]])
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &[at(2.0, 2.0), at(3.0, 2.0), at(4.0, 2.0)],
        )
        .build()
}

fn note_at(w: &World, record: &mut Record, tick: u32, events: &[PresentationEvent]) {
    let mut q = EventQueue::default();
    for e in events {
        q.push(e.clone());
    }
    note(
        record,
        &q,
        &Reads {
            mission: &w.mission,
            content: &w.content,
            forces: &w.forces,
            map: &w.map,
            clock: Tick(tick),
        },
    );
}

fn taken(sector: SectorId, by: Side) -> PresentationEvent {
    PresentationEvent::SectorTaken {
        sector: sector.0,
        by,
    }
}

#[test]
#[allow(clippy::too_many_lines)] // one event of each kind, and what it became
fn each_event_lands_as_its_count_and_moment() {
    let w = world();
    let mut r = Record::default();
    note_at(
        &w,
        &mut r,
        3,
        &[
            PresentationEvent::AssaultStarted,
            PresentationEvent::WaveArrived { wave: 0 },
        ],
    );
    // The defender's three soldiers; wave 0's twenty arrived, not at the start.
    assert_eq!(r.counts().start.defender, 3);
    assert_eq!(r.counts().start.attacker, 0);
    assert_eq!(r.counts().arrived, 20);
    let barrage = w.content.ability_id("artillery_barrage").unwrap();
    note_at(
        &w,
        &mut r,
        7,
        &[
            PresentationEvent::SquadBroke {
                squad: SQUAD,
                side: Side::Defender,
                unit: 0,
                at: at(5.0, 5.0),
            },
            PresentationEvent::SquadDestroyed {
                squad: SQUAD,
                side: Side::Defender,
                unit: 0,
                at: at(6.0, 5.0),
            },
            PresentationEvent::Intel {
                report: Report::Massing {
                    sector: A,
                    at: at(30.0, 4.0),
                    armor: false,
                },
            },
            PresentationEvent::Intel {
                report: Report::Attacking { sector: A },
            },
            PresentationEvent::StrikeCalled {
                side: Side::Attacker,
                ability: barrage.0,
                at: at(4.0, 4.0),
            },
            PresentationEvent::Wired {
                bridge: DestructibleId(0),
                side: Side::Defender,
            },
            PresentationEvent::Demolished {
                target: DestructibleId(0),
            },
            PresentationEvent::Shot {
                from: at(0.0, 0.0),
                to: at(1.0, 1.0),
                weapon: 0,
                side: Side::Defender,
                hit: false,
            },
        ],
    );
    let c = r.counts();
    assert_eq!(c.spent.attacker, w.content.ability(barrage).cost);
    assert_eq!((c.strikes.attacker, c.strikes.defender), (1, 0));
    assert_eq!(c.blown, 1);
    let kinds: Vec<Moment> = r.moments().iter().map(|t| t.moment).collect();
    assert_eq!(
        kinds,
        [
            Moment::Wave { wave: 0 },
            Moment::SquadBroke {
                side: Side::Defender,
                unit: 0,
                at: at(5.0, 5.0)
            },
            Moment::SquadDestroyed {
                side: Side::Defender,
                unit: 0,
                at: at(6.0, 5.0)
            },
            Moment::Massing {
                sector: A,
                at: at(30.0, 4.0)
            },
            Moment::Attacking { sector: A },
            Moment::Strike {
                side: Side::Attacker,
                ability: barrage,
                at: at(4.0, 4.0)
            },
            Moment::Wired {
                bridge: DestructibleId(0),
                side: Side::Defender
            },
            Moment::Blown {
                bridge: DestructibleId(0)
            },
        ]
    );
    let ticks: Vec<u32> = r.moments().iter().map(|t| t.tick).collect();
    assert_eq!(ticks, [3, 7, 7, 7, 7, 7, 7, 7]);
}

#[test]
fn a_sector_lost_twice_and_retaken_once_counts_so() {
    let w = world();
    let mut r = Record::default();
    note_at(&w, &mut r, 10, &[taken(A, Side::Attacker)]);
    note_at(&w, &mut r, 20, &[taken(A, Side::Defender)]);
    note_at(&w, &mut r, 30, &[taken(A, Side::Attacker)]);
    // The attacker's own sector changing hands is neither.
    note_at(&w, &mut r, 40, &[taken(B, Side::Defender)]);
    assert_eq!((r.counts().lost, r.counts().retaken), (2, 1));
    assert_eq!(r.moments().len(), 4);
}

#[test]
fn the_breach_is_the_first_sector_lost_and_what_led_there() {
    let w = world();
    let mut r = Record::default();
    let broke = |x: f32| PresentationEvent::SquadBroke {
        squad: SQUAD,
        side: Side::Defender,
        unit: 0,
        at: at(x, 4.0),
    };
    let massing = |sector| PresentationEvent::Intel {
        report: Report::Massing {
            sector,
            at: at(30.0, 4.0),
            armor: false,
        },
    };
    let strike = |side, x: f32| PresentationEvent::StrikeCalled {
        side,
        ability: 0,
        at: at(x, 4.0),
    };
    note_at(&w, &mut r, 5, &[massing(B)]);
    note_at(&w, &mut r, 8, &[massing(A), massing(A)]);
    // In A: one broke, one strike of the enemy's, one of the player's (not counted); in B:
    // one broke (not counted).
    note_at(
        &w,
        &mut r,
        9,
        &[
            broke(5.0),
            broke(30.0),
            strike(Side::Attacker, 4.0),
            strike(Side::Defender, 6.0),
        ],
    );
    assert_eq!(breach(&r, &w.map, Side::Defender), None);
    note_at(&w, &mut r, 12, &[taken(A, Side::Attacker)]);
    // After the fall: not counted.
    note_at(&w, &mut r, 13, &[broke(5.0)]);
    assert_eq!(
        breach(&r, &w.map, Side::Defender),
        Some(Breach {
            sector: A,
            taken: 12,
            reported: Some(8),
            broke: 1,
            destroyed: 0,
            strikes: 1,
        })
    );
}

#[test]
fn a_breach_nobody_reported_has_no_report() {
    let w = world();
    let mut r = Record::default();
    note_at(&w, &mut r, 12, &[taken(A, Side::Attacker)]);
    note_at(
        &w,
        &mut r,
        14,
        &[PresentationEvent::Intel {
            report: Report::Massing {
                sector: A,
                at: at(30.0, 4.0),
                armor: false,
            },
        }],
    );
    let b = breach(&r, &w.map, Side::Defender).unwrap();
    assert_eq!(b.reported, None);
}
