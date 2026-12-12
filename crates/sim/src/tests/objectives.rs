//! Objectives through the full pipeline (plan M10, Step 8): a line held to the end, a line
//! broken, wiring under fire, the demolition decision, a deadline missed, and the world
//! that stops once the battle is decided.

use crate::core::clock::{Duration, Tick};
use crate::core::ids::{DestructibleId, SectorId};
use crate::forces::{Side, SquadOrder, SquadRef};
use crate::mission::Phase;
use crate::objectives::{LossReason, ObjectiveKind, Outcome, WinReason};
use crate::orders::{Command, Order};
use crate::output::PresentationEvent;
use crate::score::TermKind;
use crate::testing::{TestMap, TestWorld, at, rect, step};
use crate::world::World;

const TICKS_PER_SECOND: u32 = 20;
const SEEDS: u64 = 20;

/// 400 × 40 m, open: sector A (the rear) at x < 80 m, B at 80–200 m, C (the attacker's)
/// beyond.
fn three_sectors() -> TestMap {
    let row = format!("{}{}{}", "A".repeat(40), "B".repeat(60), "C".repeat(100));
    let rows: Vec<&str> = vec![row.as_str(); 20];
    TestMap::open(200, 20).sectors(&rows)
}

/// Runs until the battle is decided or `seconds` pass; the events of every tick.
fn run_until_resolved(w: &mut World, seconds: u32) -> Vec<(u32, PresentationEvent)> {
    let mut events = Vec::new();
    for _ in 0..seconds * TICKS_PER_SECOND {
        let tick = w.clock.0;
        for e in step(w, &[]).events {
            events.push((tick, e));
        }
        if w.phase.resolved() {
            break;
        }
    }
    events
}

fn outcome(w: &World) -> Option<Outcome> {
    match w.phase {
        Phase::Resolved { outcome, .. } => Some(outcome),
        _ => None,
    }
}

fn result(w: &World) -> crate::mission::MissionResult {
    crate::mission::result(
        w.phase,
        &crate::mission::ResolveReads {
            mission: &w.mission,
            record: &w.record,
            territory: &w.territory,
            forces: &w.forces,
            map: &w.map,
            supplies: &w.supplies,
            clock: w.clock,
        },
    )
    .expect("resolved")
}

#[test]
fn a_held_line_is_won_exactly_when_the_clock_runs_out() {
    for seed in 0..SEEDS {
        // Two rifle squads holding B; an enemy squad that stays out of range in C.
        let mut w = TestWorld::shipped()
            .seed(seed)
            .map(three_sectors())
            .attacker_holds(&['C'])
            .objective(ObjectiveKind::HoldTheLine, &['B'], 120.0)
            .squad(
                "rifle_squad",
                Side::Defender,
                SquadOrder::Hold,
                &[at(140.0, 18.0), at(141.0, 18.0), at(142.0, 18.0)],
            )
            .squad(
                "rifle_squad",
                Side::Defender,
                SquadOrder::Hold,
                &[at(140.0, 22.0), at(141.0, 22.0)],
            )
            .squad(
                "rifle_squad",
                Side::Attacker,
                SquadOrder::Hold,
                &[at(395.0, 20.0)],
            )
            .build();
        run_until_resolved(&mut w, 200);
        assert_eq!(
            w.phase,
            Phase::Resolved {
                since: Tick(0),
                at: Tick(2400),
                outcome: Outcome::Won {
                    reason: WinReason::Held
                }
            },
            "seed {seed}"
        );
        assert_eq!(w.clock, Tick(2400));
        let card = result(&w).card.unwrap();
        let count = |kind| card.terms.iter().find(|t| t.kind == kind).unwrap().count;
        // A and B are the defender's; all five soldiers stand in them.
        assert_eq!(count(TermKind::Held), 2);
        assert_eq!(count(TermKind::Kept), 5);
        assert_eq!(count(TermKind::SecondsLeft), 0);
    }
}

#[test]
fn a_kept_sector_taken_loses_the_tick_its_capture_completes() {
    let mut w = TestWorld::shipped()
        .map(three_sectors())
        .attacker_holds(&['C'])
        .objective(ObjectiveKind::HoldTheLine, &['B'], 300.0)
        // A defender far in the rear, out of the riflemen's reach: B is empty.
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &[at(2.0, 20.0)],
        )
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Assault {
                to: at(150.0, 20.0),
            },
            &(0..10u8)
                .map(|i| at(380.0, 2.0 + 4.0 * f32::from(i)))
                .collect::<Vec<_>>(),
        )
        .build();
    let events = run_until_resolved(&mut w, 300);
    let taken = events
        .iter()
        .find(|(_, e)| {
            *e == PresentationEvent::SectorTaken {
                sector: 1,
                by: Side::Attacker,
            }
        })
        .map(|(tick, _)| *tick)
        .expect("B was taken");
    assert_eq!(
        w.phase,
        Phase::Resolved {
            since: Tick(0),
            at: Tick(taken + 1),
            outcome: Outcome::Lost {
                reason: LossReason::SectorLost {
                    sector: SectorId(1)
                }
            }
        }
    );
    let r = result(&w);
    assert_eq!(r.card, None);
    let breach = r.breach.unwrap();
    assert_eq!((breach.sector, breach.taken), (SectorId(1), taken));
    assert!(
        events
            .iter()
            .any(|(_, e)| matches!(e, PresentationEvent::MissionResolved { .. }))
    );
}

/// 120 × 40 m, a river at x = 56–64 m with one bridge (y = 18–22 m).
fn river() -> TestMap {
    let row = format!("{}~~~~{}", ".".repeat(28), ".".repeat(28));
    let rows: Vec<&str> = vec![row.as_str(); 20];
    TestMap::rows(&rows).bridge("Bridge", rect(27, 9, 6, 2))
}

const BRIDGE: DestructibleId = DestructibleId(0);

/// Engineers next to the bridge's west end, wiring it.
fn wiring(seed: u64) -> TestWorld {
    let soldiers: Vec<_> = (0..6u8)
        .map(|i| at(50.0 + f32::from(i % 3), 18.0 + 2.0 * f32::from(i / 3)))
        .collect();
    TestWorld::shipped().seed(seed).map(river()).squad(
        "engineers",
        Side::Defender,
        SquadOrder::Wire { bridge: BRIDGE },
        &soldiers,
    )
}

/// The tick the defender's `Wired` came, within `seconds`.
fn wired_at(w: &mut World, seconds: u32) -> Option<u32> {
    for _ in 0..seconds * TICKS_PER_SECOND {
        let tick = w.clock.0;
        let wired = step(w, &[]).events.into_iter().any(|e| {
            e == PresentationEvent::Wired {
                bridge: BRIDGE,
                side: Side::Defender,
            }
        });
        if wired {
            return Some(tick);
        }
    }
    None
}

#[test]
fn engineers_under_fire_wire_late_or_never() {
    let mut quiet = wiring(1).build();
    let need = quiet.content.combat().wire.work.0;
    // Unopposed: a full squad's work, to the tick (the first tick of work is tick 0).
    assert_eq!(wired_at(&mut quiet, 120), Some(need / 6 - 1));
    for seed in 0..5 {
        let mut w = wiring(seed)
            .squad(
                "mg_team",
                Side::Attacker,
                SquadOrder::Hold,
                &[at(80.0, 18.0), at(81.0, 20.0), at(80.0, 22.0)],
            )
            .build();
        let at = wired_at(&mut w, 120);
        assert!(at.is_none_or(|t| t > need / 6), "seed {seed}: {at:?}");
    }
}

/// A demolish objective on the bridge, with two rifle squads holding a bridgehead on the
/// east bank, the bridge wired, and an enemy squad far east.
fn bridgehead(seed: u64) -> World {
    let map = river().sectors(&[format!("{}{}", "A".repeat(30), "B".repeat(30)).as_str(); 20]);
    let mut w = TestWorld::shipped()
        .seed(seed)
        .map(map)
        .home(Side::Defender, at(2.0, 20.0))
        .objective(
            ObjectiveKind::Demolish {
                bridges: vec![BRIDGE],
            },
            &['A'],
            300.0,
        )
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &[at(20.0, 20.0)],
        )
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &(0..5u8)
                .map(|i| at(80.0, 12.0 + 4.0 * f32::from(i)))
                .collect::<Vec<_>>(),
        )
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &(0..5u8)
                .map(|i| at(84.0, 12.0 + 4.0 * f32::from(i)))
                .collect::<Vec<_>>(),
        )
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &[at(238.0, 20.0)],
        )
        .build();
    let work = w.content.combat().wire.work;
    w.charges.set(Side::Defender, BRIDGE, work);
    w
}

fn blow() -> Command {
    Command::new(Order::Blow { bridge: BRIDGE })
}

fn term(w: &World, kind: TermKind) -> u32 {
    let card = result(w).card.expect("a win");
    card.terms.iter().find(|t| t.kind == kind).unwrap().count
}

#[test]
fn bringing_the_bridgehead_back_keeps_soldiers_and_costs_time() {
    for seed in 0..3 {
        // (a) Blow at once: the bridgehead is cut off.
        let mut now = bridgehead(seed);
        step(&mut now, &[blow()]);
        assert_eq!(
            outcome(&now),
            Some(Outcome::Won {
                reason: WinReason::BridgesDown
            })
        );
        // (b) Recall it, and blow once it's across.
        let mut later = bridgehead(seed);
        let squads: Vec<SquadRef> = later
            .forces
            .squads
            .iter()
            .filter(|(_, s)| s.side == Side::Defender)
            .map(|(id, _)| SquadRef::of(id))
            .skip(1)
            .collect();
        let recall: Vec<Command> = squads
            .iter()
            .map(|&squad| {
                Command::new(Order::Advance {
                    squad,
                    to: at(30.0, 20.0),
                })
            })
            .collect();
        step(&mut later, &recall);
        for _ in 0..60 * TICKS_PER_SECOND {
            step(&mut later, &[]);
        }
        step(&mut later, &[blow()]);
        assert_eq!(
            outcome(&later),
            Some(Outcome::Won {
                reason: WinReason::BridgesDown
            })
        );
        assert!(term(&later, TermKind::Kept) > term(&now, TermKind::Kept));
        assert!(term(&later, TermKind::SecondsLeft) < term(&now, TermKind::SecondsLeft));
    }
}

#[test]
fn a_bridge_never_blown_loses_at_the_deadline() {
    let mut w = bridgehead(1);
    w.mission.objective.as_mut().unwrap().seconds = Duration::from_seconds(60.0);
    run_until_resolved(&mut w, 100);
    assert_eq!(
        w.phase,
        Phase::Resolved {
            since: Tick(0),
            at: Tick(1200),
            outcome: Outcome::Lost {
                reason: LossReason::BridgesStanding
            }
        }
    );
}

#[test]
fn once_decided_the_world_stops() {
    let mut w = bridgehead(2);
    step(&mut w, &[blow()]);
    assert!(w.phase.resolved());
    let (hash, clock) = (crate::output::state_hash(&w), w.clock);
    for _ in 0..10 {
        let out = step(&mut w, &[]);
        assert_eq!(out.events, []);
    }
    let out = step(&mut w, &[blow(), Command::new(Order::StartAssault)]);
    let reasons: Vec<&str> = out
        .events
        .iter()
        .map(|e| match e {
            PresentationEvent::CommandRejected { reason, .. } => reason.as_str(),
            other => panic!("unexpected {other:?}"),
        })
        .collect();
    assert_eq!(reasons, ["The battle is over", "The battle is over"]);
    assert_eq!(crate::output::state_hash(&w), hash);
    assert_eq!(w.clock, clock);
}
