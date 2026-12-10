//! The traits at work: what a learning doctrine says when its losses turn it away, and an
//! adaptive one shifting a gathering whose target is reinforced in sight, and pushing on
//! through a sector that fell fast.

use super::*;
use crate::ai::scenario::{Log, NORTH, SECOND, SOUTH, attackers, run_until, world};
use crate::content::{AdaptsDef, ContentDef, LearnsDef};
use crate::core::math::Scalar;
use crate::forces::{Side, SquadOrder};
use crate::testing::{at, refresh, shipped_content};
use crate::world::World;

fn scores(sector: u16, total: Scalar, fresh: Scalar) -> Scores {
    Scores {
        sector: SectorId(sector),
        weakness: 0.0,
        depth: 0.0,
        reach: 0.0,
        persistence: 0.0,
        armor_safety: 0.0,
        fresh,
        total,
    }
}

#[test]
fn a_learner_says_when_its_losses_turned_it_away() {
    let content = shipped_content();
    let mut tuning = content
        .doctrine(content.doctrine_id("steamroller").unwrap())
        .clone();
    tuning.target.weights.fresh = 1.0;
    tuning.target.tie = 0.0;
    // It lost most at 1 (fresh 0): without that it would still lead.
    let lost = [scores(1, 0.9, 0.0), scores(3, 1.2, 1.0)];
    let mut out = Decision::default();
    let rng = &mut Rng::new(1, 1);
    // Without the trait, nothing said.
    assert_eq!(
        pick(&tuning, &lost, Some(SectorId(1)), rng, &mut out),
        Some(SectorId(3))
    );
    assert_eq!(out.reports, []);
    tuning.traits.learns = Some(crate::content::Learns { spread: 1.0 });
    assert_eq!(
        pick(&tuning, &lost, Some(SectorId(1)), rng, &mut out),
        Some(SectorId(3))
    );
    assert_eq!(
        out.reports,
        [Report::Avoiding {
            sector: SectorId(1)
        }]
    );
    // A target that lost on its own merits isn't avoided for its losses.
    let mut out = Decision::default();
    let beaten = [scores(1, 0.5, 1.0), scores(3, 1.2, 1.0)];
    pick(&tuning, &beaten, Some(SectorId(1)), rng, &mut out);
    assert_eq!(out.reports, []);
}

fn adaptive(shift: Scalar, exploit: Scalar) -> impl FnOnce(&mut ContentDef) {
    move |c| {
        let d = c
            .doctrines
            .iter_mut()
            .find(|d| d.id == "steamroller")
            .unwrap();
        // A long gathering, to see it shift.
        d.timing.staging.min = 200.0;
        d.timing.staging.max = 300.0;
        d.traits.adapts = Some(AdaptsDef { shift, exploit });
        d.traits.learns = Some(LearnsDef {
            fresh: 0.0,
            spread: 1.0,
        });
        d.support.bombard = None;
    }
}

#[test]
fn a_gathering_shifts_once_when_its_target_is_reinforced_in_sight() {
    // Rifles far back in both west sectors, out of sight.
    // It weighs what it sees, not how near it stands.
    let tune = |c: &mut ContentDef| {
        adaptive(0.1, 0.0)(c);
        let d = c
            .doctrines
            .iter_mut()
            .find(|d| d.id == "steamroller")
            .unwrap();
        d.target.weights.weakness = 1.0;
        d.target.weights.reach = 0.0;
    };
    let mut w = world("steamroller", &[&[("rifle_squad", 4)]], 600.0, tune)
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &[
                at(110.0, 50.0),
                at(110.0, 54.0),
                at(110.0, 58.0),
                at(110.0, 62.0),
            ],
        )
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &[
                at(110.0, 340.0),
                at(110.0, 344.0),
                at(110.0, 348.0),
                at(110.0, 352.0),
            ],
        )
        .build();
    let mut log = Log::default();
    // Everyone stands in the staging zone; it launches no sooner than 200 s.
    run_until(&mut w, &mut log, 150 * SECOND, |_, _| false);
    let (_, target) = log.massing()[0];
    // The target's defenders come forward to the bridge, in sight of the gathering.
    let y = if target == NORTH { 50.0 } else { 350.0 };
    let squad = w
        .forces
        .squads
        .iter()
        .find(|(id, s)| {
            s.side == Side::Defender
                && w.rosters
                    .get(*id)
                    .is_some_and(|r| (r.centroid.y - y).abs() < 30.0)
        })
        .map(|(id, _)| id)
        .unwrap();
    let members = w.rosters.get(squad).unwrap().members.to_vec();
    for (a, dy) in members.iter().zip([-6.0, -2.0, 2.0, 6.0]) {
        // The west end of the bridge, 130 m from the staging point: in sight.
        w.forces.agents.get_mut(*a).unwrap().pos = at(194.0, y + dy);
    }
    refresh(&mut w);
    let shifted = |_: &World, l: &Log| {
        l.reports
            .iter()
            .any(|(_, r)| matches!(r, Report::Shifting { .. }))
    };
    let other = if target == NORTH { SOUTH } else { NORTH };
    assert!(
        run_until(&mut w, &mut log, 10 * SECOND, shifted),
        "{:?}",
        log.reports
    );
    let shifts = log.of(|r| match r {
        Report::Shifting { from, to } => Some((*from, *to)),
        _ => None,
    });
    assert_eq!(shifts.len(), 1);
    assert_eq!(shifts[0].1, (target, other));
    // A massing on the new target with it.
    assert!(
        log.massing()
            .iter()
            .any(|&(t, s)| t == shifts[0].0 && s == other)
    );
    let _ = attackers(&w);
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}

#[test]
fn a_sector_that_fell_fast_it_pushes_straight_on_through() {
    // Nobody defends the west bank: the first crossing falls fast.
    let mut w = world(
        "steamroller",
        &[&[("rifle_squad", 4)]],
        600.0,
        adaptive(10.0, 600.0),
    )
    .build();
    let mut log = Log::default();
    let exploited = |_: &World, l: &Log| {
        l.reports
            .iter()
            .any(|(_, r)| matches!(r, Report::Exploiting { .. }))
    };
    assert!(
        run_until(&mut w, &mut log, 600 * SECOND, exploited),
        "{:?}",
        log.reports
    );
    let (at, next) = log.of(|r| match r {
        Report::Exploiting { sector } => Some(*sector),
        _ => None,
    })[0];
    // Straight in: attacking the next sector in the same decision, no massing for it.
    assert!(log.attacking().contains(&(at, next)), "{:?}", log.reports);
    assert!(
        !log.massing().iter().any(|&(_, s)| s == next),
        "{:?}",
        log.reports
    );
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}
