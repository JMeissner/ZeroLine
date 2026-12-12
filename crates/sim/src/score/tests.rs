use super::*;
use crate::core::clock::Tick;
use crate::forces::{Side, SquadOrder};
use crate::mission::Phase;
use crate::objectives::{LossReason, ObjectiveKind, Outcome};
use crate::testing::{TestMap, TestWorld, at, rect};
use crate::world::World;

/// 40 × 8 m: home sector A west of a river, sector C (the defender's too) east of it, B (the
/// attacker's) beyond. A bridge joins A and C; `blown`: it's down.
fn world(blown: bool) -> World {
    let map = TestMap::rows(&["........~~.........."; 4])
        .sectors(&["AAAAAAAAACCCCCBBBBBB"; 4])
        .bridge("Bridge", rect(7, 1, 4, 1));
    let mut w = TestWorld::new()
        .map(map)
        .home(Side::Defender, at(1.0, 4.0))
        .attacker_holds(&['B'])
        .objective(ObjectiveKind::HoldTheLine, &['A'], 120.0)
        .squad(
            "soldier",
            Side::Defender,
            SquadOrder::Hold,
            &[at(2.0, 2.0), at(3.0, 2.0), at(4.0, 2.0)],
        )
        .squad(
            "soldier",
            Side::Defender,
            SquadOrder::Hold,
            &[at(22.0, 2.0), at(23.0, 2.0)],
        )
        .build();
    if blown {
        let mut q = crate::core::events::EventQueue::default();
        q.push(crate::core::events::Demolish {
            target: crate::core::ids::DestructibleId(0),
        });
        let mut changes = crate::core::events::EventQueue::default();
        crate::map::demolish(
            &mut w.map,
            &w.content,
            &q,
            &mut changes,
            &mut crate::core::events::EventQueue::default(),
            &mut crate::core::events::EventQueue::default(),
            &mut crate::core::events::EventQueue::default(),
        );
        crate::territory::update(
            &mut w.territory,
            &w.forces,
            &w.map,
            &w.content,
            w.clock,
            &changes,
            &mut crate::core::events::EventQueue::default(),
        );
    }
    w
}

fn card_of(w: &World, held: u32, reason: WinReason, supplies: u32) -> ScoreCard {
    card(&Reads {
        mission: &w.mission,
        objective: w.mission.objective.as_ref().unwrap(),
        record: &w.record,
        territory: &w.territory,
        forces: &w.forces,
        map: &w.map,
        supplies,
        held: Duration(held * 20),
        reason,
    })
}

fn counts(card: &ScoreCard) -> Vec<(TermKind, u32, u32)> {
    card.terms
        .iter()
        .map(|t| (t.kind, t.count, t.points))
        .collect()
}

#[test]
fn each_term_counts_from_the_end_state() {
    let w = world(false);
    let card = card_of(&w, 50, WinReason::AttackSpent, 120);
    assert_eq!(
        counts(&card),
        [
            (TermKind::Held, 2, 800),
            (TermKind::Retaken, 0, 0),
            (TermKind::Kept, 5, 50),
            (TermKind::Supplies, 120, 120),
            (TermKind::SecondsLeft, 70, 350),
        ]
    );
    assert_eq!(card.total, 1320);
    assert_eq!(card.tier, Tier::Silver);
    // Held to the end: no seconds left.
    let held = card_of(&w, 120, WinReason::Held, 0);
    assert_eq!(held.terms[4].count, 0);
}

#[test]
fn soldiers_cut_off_from_home_are_not_kept() {
    let w = world(true);
    let card = card_of(&w, 120, WinReason::Held, 0);
    assert_eq!(card.terms[2].count, 3);
}

#[test]
fn the_tier_is_the_highest_threshold_reached() {
    let mut w = world(false);
    let o = w.mission.objective.as_mut().unwrap();
    o.score.per = crate::objectives::ScoreWeights {
        held: 0,
        retaken: 0,
        kept: 0,
        supplies: 1,
        seconds_left: 0,
    };
    let tier = |supplies| card_of(&w, 120, WinReason::Held, supplies).tier;
    assert_eq!(tier(0), Tier::Bronze);
    assert_eq!(tier(999), Tier::Bronze);
    assert_eq!(tier(1000), Tier::Silver);
    assert_eq!(tier(1999), Tier::Silver);
    assert_eq!(tier(2000), Tier::Gold);
    assert_eq!(tier(3000), Tier::Platinum);
    assert_eq!(tier(3999), Tier::Platinum);
    assert_eq!(tier(4000), Tier::Diamond);
}

#[test]
fn a_loss_has_no_card() {
    let w = world(false);
    let reads = crate::mission::ResolveReads {
        mission: &w.mission,
        record: &w.record,
        territory: &w.territory,
        forces: &w.forces,
        map: &w.map,
        supplies: &w.supplies,
        clock: w.clock,
    };
    let lost = Phase::Resolved {
        since: Tick(0),
        at: Tick(200),
        outcome: Outcome::Lost {
            reason: LossReason::ForceGone,
        },
    };
    let result = crate::mission::result(lost, &reads).unwrap();
    assert_eq!(result.card, None);
    assert!((result.held - 10.0).abs() < 1e-6);
    let won = Phase::Resolved {
        since: Tick(0),
        at: Tick(200),
        outcome: Outcome::Won {
            reason: WinReason::AttackSpent,
        },
    };
    let card = crate::mission::result(won, &reads).unwrap().card.unwrap();
    assert_eq!(card.terms[4].count, 110);
    assert_eq!(crate::mission::result(Phase::Prep, &reads), None);
}
