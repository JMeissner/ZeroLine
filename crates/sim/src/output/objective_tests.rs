//! Snapshot v9 and the events of M10: the wiring bits, the objective word and clock, and who
//! gets `wired`, `defense` and `missionResolved`.

use crate::core::clock::{Duration, Tick};
use crate::core::ids::{DestructibleId, SectorId};
use crate::forces::Side;
use crate::mission::Phase;
use crate::objectives::{LossReason, ObjectiveKind, Outcome, WinReason};
use crate::output::{NO_CLOCK, PresentationEvent, View};
use crate::testing::{TestMap, TestWorld, rect};
use crate::world::World;

/// A bridge and a house, the defender holding sector A, a 120 s objective.
fn world() -> World {
    TestWorld::shipped()
        .map(
            TestMap::rows(&["....~~....", "....~~...."])
                .bridge("Bridge", rect(3, 0, 4, 1))
                .building("House", rect(8, 1, 1, 1), 2),
        )
        .objective(ObjectiveKind::HoldTheLine, &['A'], 120.0)
        .build()
}

#[test]
fn the_wiring_bits_count_up_for_the_wiring_side_only() {
    let mut w = world();
    let work = w.content.combat().wire.work;
    w.charges
        .set(Side::Defender, DestructibleId(0), Duration(work.0 / 2));
    let bridge = |w: &World, view| {
        let mut w = w.clone();
        w.clock = Tick(0);
        super::snapshot(&w, view).destructibles().next().unwrap()
    };
    assert_eq!(bridge(&w, View::of(Side::Defender)).wiring, 63);
    assert_eq!(bridge(&w, View::of(Side::Attacker)).wiring, 0);
    assert_eq!(bridge(&w, View::All).wiring, 0);
    w.charges.set(Side::Defender, DestructibleId(0), work);
    assert_eq!(bridge(&w, View::of(Side::Defender)).wiring, 127);
    let house = super::snapshot(&w, View::of(Side::Defender))
        .destructibles()
        .nth(1)
        .unwrap();
    assert_eq!(house.wiring, 0);
}

#[test]
fn the_header_carries_the_clock_and_the_outcome() {
    let mut w = world();
    w.clock = Tick(400);
    let snap = super::snapshot(&w, View::of(Side::Defender));
    assert_eq!(snap.ticks_left(), 2000);
    assert_eq!(snap.outcome(), None);
    w.phase = Phase::Prep;
    assert_eq!(super::snapshot(&w, View::All).ticks_left(), NO_CLOCK);
    let lost = Outcome::Lost {
        reason: LossReason::SectorLost {
            sector: SectorId(0),
        },
    };
    w.phase = Phase::Resolved {
        since: Tick(0),
        at: Tick(400),
        outcome: lost,
    };
    let snap = super::snapshot(&w, View::of(Side::Defender));
    assert_eq!(snap.ticks_left(), NO_CLOCK);
    assert_eq!(snap.outcome(), Some(lost));
    assert!(snap.phase().resolved());
    let won = Outcome::Won {
        reason: WinReason::BridgesDown,
    };
    w.phase = Phase::Resolved {
        since: Tick(0),
        at: Tick(400),
        outcome: won,
    };
    assert_eq!(super::snapshot(&w, View::All).outcome(), Some(won));
    // Without an objective, no clock.
    let mut w = world();
    w.mission.objective = None;
    assert_eq!(super::snapshot(&w, View::All).ticks_left(), NO_CLOCK);
}

#[test]
fn wired_goes_to_its_side_and_the_result_to_everyone() {
    let w = world();
    let mut events = crate::core::events::EventQueue::default();
    events.push(PresentationEvent::Wired {
        bridge: DestructibleId(0),
        side: Side::Defender,
    });
    events.push(PresentationEvent::Defense {
        defense: crate::setup::Defense::default(),
    });
    let mut all = w.events.clone();
    all.out = events;
    let out = super::collect(&mut all, &w.vision, &w.map, &w.mission);
    assert_eq!(out.events_for(View::of(Side::Defender)).events.len(), 2);
    assert_eq!(out.events_for(View::of(Side::Attacker)).events.len(), 0);
}

#[test]
fn the_catalog_lists_the_objective_and_who_wires() {
    let w = world();
    let catalog = crate::content::Catalog::new(&w.content, w.vision.info(), &w.mission, &w.map);
    let json = serde_json::to_value(&catalog).unwrap();
    assert_eq!(json["units"][3]["wires"], true);
    assert_eq!(json["units"][0]["wires"], false);
    let o = &json["mission"]["objective"];
    assert_eq!(o["kind"], "holdTheLine");
    assert_eq!(o["seconds"], 120.0);
    assert_eq!(o["keep"], serde_json::json!([0]));
    assert_eq!(o["bridges"], serde_json::json!([]));
    assert_eq!(o["score"]["tiers"]["gold"], 2000);
    assert_eq!(o["score"]["per"]["secondsLeft"], 5);
    assert!(json["mission"].get("briefing").is_none());
}
