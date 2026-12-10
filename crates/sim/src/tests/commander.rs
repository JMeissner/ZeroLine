//! The enemy commander through the full pipeline (M8's done criterion, in code): every push
//! is telegraphed, the commander sees only what its side sees, the reserve follows a push
//! that's winning, a cut target is dropped, and a defense that reads the reports holds
//! better than one that doesn't. As with the matchups, the numbers encode the intent: when
//! one fails, tune `content/doctrines.json` (then the map), not the test.
//!
//! The two-axis map (`testing::two_axis`): a river north–south with a bridge in the north
//! and one in the south; the attacker holds *East north* and *East south* (staging points
//! 120 m from the river), the defender *West north*, *West south* and *Rear* behind them;
//! one entry on the east edge between the two.

use crate::ai::Report;
use crate::core::ids::{DestructibleId, SectorId, SquadId};
use crate::core::math::Vec2;
use crate::forces::{Side, SquadOrder};
use crate::orders::{Command, Order};
use crate::output::{PresentationEvent, View};
use crate::testing::{TestWorld, at, rect, step, two_axis};
use crate::tests::matchups::line;
use crate::world::World;

pub(crate) mod reading;
mod truth;

const TICKS_PER_SECOND: u32 = 20;
const SEEDS: u64 = 20;
const REAR: SectorId = SectorId(0);
pub(crate) const NORTH: SectorId = SectorId(1);
pub(crate) const SOUTH: SectorId = SectorId(3);
const NORTH_BRIDGE: DestructibleId = DestructibleId(0);

/// What a battle reported, with ticks.
#[derive(Default)]
pub(crate) struct Run {
    pub(crate) reports: Vec<(u32, Report)>,
    pub(crate) rejected: Vec<String>,
    /// The sectors the attacker took, with ticks.
    pub(crate) taken: Vec<(u32, SectorId)>,
}

impl Run {
    pub(crate) fn massing(&self) -> Vec<(u32, SectorId, Vec2)> {
        self.reports
            .iter()
            .filter_map(|&(t, r)| match r {
                Report::Massing { sector, at, .. } => Some((t, sector, at)),
                _ => None,
            })
            .collect()
    }

    fn first_target(&self) -> Option<SectorId> {
        self.massing().first().map(|m| m.1)
    }

    fn tick_of(&self, kind: fn(&Report) -> bool) -> Option<u32> {
        self.reports.iter().find(|(_, r)| kind(r)).map(|(t, _)| *t)
    }
}

/// One step; records the commander's reports and rejections. Returns the step's events.
pub(crate) fn tick(w: &mut World, run: &mut Run, commands: &[Command]) -> Vec<PresentationEvent> {
    let t = w.clock.0;
    let events = step(w, commands).events;
    for e in &events {
        match e {
            PresentationEvent::Intel { report } => run.reports.push((t, *report)),
            PresentationEvent::CommanderRejected { reason, command } => {
                run.rejected.push(format!("{reason}: {command:?}"));
            }
            PresentationEvent::SectorTaken {
                sector,
                by: Side::Attacker,
            } => run.taken.push((t, SectorId(*sector))),
            _ => {}
        }
    }
    events
}

/// The two-axis map, the attacker holding the east bank under *Steamroller*, waves every
/// 60 s of `wave` (all holding), and these defenders (holding).
fn world(seed: u64, wave: &[(&str, u32)], waves: usize, defenders: &[(&str, Vec<Vec2>)]) -> World {
    builder(seed, wave, waves, defenders).build()
}

/// `world`, not yet built (to add abilities).
pub(crate) fn builder(
    seed: u64,
    wave: &[(&str, u32)],
    waves: usize,
    defenders: &[(&str, Vec<Vec2>)],
) -> TestWorld {
    let groups: Vec<(&str, u32, SquadOrder)> = wave
        .iter()
        .map(|&(u, n)| (u, n, SquadOrder::Hold))
        .collect();
    let list: Vec<&[(&str, u32, SquadOrder)]> = vec![&groups[..]; waves];
    let mut t = TestWorld::shipped()
        .seed(seed)
        .map(two_axis('='))
        .attacker_holds(&['E', 'F'])
        .doctrine("steamroller")
        .waves(60.0, &list);
    for (unit, at) in defenders {
        t = t.squad(unit, Side::Defender, SquadOrder::Hold, at);
    }
    t
}

fn staging_min() -> u32 {
    let content = crate::testing::shipped_content();
    content
        .doctrine(content.doctrine_id("steamroller").unwrap())
        .timing
        .staging_min
        .0
}

/// Battles over many seeds, seconds to a minute each: `npm run test:slow` (`test:fast` skips them).
mod slow {
    use super::*;

    #[test]
    fn every_push_is_telegraphed() {
        for seed in 1..=4 {
            let mut w = world(seed, &[("rifle_squad", 4), ("assault_squad", 1)], 4, &[]);
            let mut run = Run::default();
            for _ in 0..450 * TICKS_PER_SECOND {
                tick(&mut w, &mut run, &[]);
                if w.clock.0.is_multiple_of(TICKS_PER_SECOND) {
                    // The snapshot's intel is the last report's, in both views.
                    let intel = w.commander.intel();
                    for side in Side::BOTH {
                        assert_eq!(crate::output::snapshot(&w, View::of(side)).intel(), intel);
                    }
                    match run.reports.last().map(|r| r.1) {
                        Some(Report::Massing { sector, at, .. }) => assert!(matches!(
                            intel, crate::ai::Intel::Massing { sector: s, at: a, .. } if s == sector && a == at
                        )),
                        Some(
                            Report::Attacking { sector } | Report::ReserveCommitted { sector },
                        ) => {
                            assert!(matches!(
                                intel, crate::ai::Intel::Attacking { sector: s, .. } if s == sector
                            ));
                        }
                        _ => {}
                    }
                }
                // Squads stand in the staging zone when the push goes in.
                if let Some(&(t, Report::Attacking { .. })) = run.reports.last()
                    && t + 1 == w.clock.0
                {
                    let (_, _, staging) = *run.massing().last().unwrap();
                    let near = attacker_squads(&w)
                        .iter()
                        .filter(|(_, c)| (*c - staging).length() < 30.0)
                        .count();
                    assert!(near > 0, "seed {seed}: nobody at {staging:?}");
                }
            }
            let mut last_massing: Option<(u32, SectorId)> = None;
            let mut attacks = 0;
            for &(t, r) in &run.reports {
                match r {
                    Report::Massing { sector, .. } => last_massing = Some((t, sector)),
                    Report::Attacking { sector } => {
                        let (m, s) = last_massing.expect("a Massing first");
                        assert_eq!(s, sector, "seed {seed}");
                        assert!(t - m >= staging_min(), "seed {seed}: {m} → {t}");
                        attacks += 1;
                    }
                    _ => {}
                }
            }
            assert!(attacks >= 2, "seed {seed}: {:?}", run.reports);
            assert!(run.rejected.is_empty(), "seed {seed}: {:?}", run.rejected);
        }
    }
}

/// Each attacker squad and its centroid.
fn attacker_squads(w: &World) -> Vec<(SquadId, Vec2)> {
    w.forces
        .squads
        .iter()
        .filter(|(_, s)| s.side == Side::Attacker)
        .filter_map(|(id, _)| w.rosters.get(id).map(|r| (id, r.centroid)))
        .collect()
}

#[test]
fn the_commander_sees_only_what_its_side_sees() {
    // A scout between the staging points sees the river's west bank up to 140 m away.
    let scout = ("rifle_squad", vec![at(300.0, 198.0), at(300.0, 202.0)]);
    let first = |seed: u64, defender: Option<(&str, Vec<Vec2>)>, house: bool| {
        let mut t = TestWorld::shipped()
            .seed(seed)
            .map(if house {
                two_axis('=').building("House", rect(52, 20, 4, 4), 12)
            } else {
                two_axis('=')
            })
            .attacker_holds(&['E', 'F'])
            .doctrine("steamroller")
            .squad(scout.0, Side::Attacker, SquadOrder::Hold, &scout.1);
        if let Some((unit, at)) = defender {
            let order = if house {
                SquadOrder::Garrison {
                    building: DestructibleId(2),
                }
            } else {
                SquadOrder::Hold
            };
            t = t.squad(unit, Side::Defender, order, &at);
        }
        let mut w = t.build();
        let mut run = Run::default();
        tick(&mut w, &mut run, &[]);
        run.first_target().expect("a Massing at the first decision")
    };
    let mut base_north = 0;
    let mut seen_north = 0;
    for seed in 1..=SEEDS {
        let base = first(seed, None, true);
        // Hidden: a garrison in a house far back in West north, out of the scout's sight.
        let hidden = first(seed, Some(("rifle_squad", line(116.0, 46.0, 10))), true);
        assert_eq!(base, hidden, "seed {seed}");
        // Seen: a squad in the open on West north's bank.
        let seen = first(seed, Some(("rifle_squad", line(186.0, 150.0, 10))), false);
        base_north += usize::from(base == NORTH);
        seen_north += usize::from(seen == NORTH);
    }
    // Without a picture the two sides tie and the seed picks; a squad seen in West north
    // sends the push south.
    assert!((4..=16).contains(&base_north), "{base_north} of {SEEDS}");
    assert!(seen_north < base_north, "{seen_north} vs {base_north}");
}

/// The first seeds (of 1–20) whose first push goes to `target`, at most `n`.
fn seeds_targeting(target: SectorId, n: usize, wave: &[(&str, u32)]) -> Vec<u64> {
    (1..=SEEDS)
        .filter(|&seed| {
            let mut w = world(seed, wave, 1, &[]);
            let mut run = Run::default();
            for _ in 0..=TICKS_PER_SECOND {
                tick(&mut w, &mut run, &[]);
            }
            run.first_target() == Some(target)
        })
        .take(n)
        .collect()
}

#[test]
fn the_reserve_follows_a_push_that_is_winning() {
    let wave = [("rifle_squad", 4)];
    let seeds = seeds_targeting(SOUTH, 2, &wave);
    assert_ne!(seeds.len(), 0);
    for seed in seeds {
        // A weak defense in West south: one rifle squad by the bridge.
        let mut w = world(seed, &wave, 3, &[("rifle_squad", line(176.0, 350.0, 10))]);
        let mut run = Run::default();
        let commit = crate::testing::shipped_content()
            .doctrine(
                crate::testing::shipped_content()
                    .doctrine_id("steamroller")
                    .unwrap(),
            )
            .push
            .commit_capture;
        let mut reached: Option<u32> = None;
        for _ in 0..400 * TICKS_PER_SECOND {
            let held_before = held(&w);
            tick(&mut w, &mut run, &[]);
            if reached.is_none() && w.territory.control(SOUTH).capture >= commit {
                reached = Some(w.clock.0);
            }
            if let Some(&(t, Report::ReserveCommitted { sector })) = run.reports.last()
                && t + 1 == w.clock.0
            {
                assert_eq!(sector, SOUTH);
                let r = reached.expect("the capture reached commit first");
                assert!(t + 1 >= r && t + 1 - r <= TICKS_PER_SECOND, "{r} {t}");
                assert!(
                    held_before > 0 && held(&w) < held_before,
                    "the reserve goes"
                );
            }
            if run.massing().len() > 1 {
                break;
            }
        }
        assert!(
            run.tick_of(|r| matches!(r, Report::ReserveCommitted { .. }))
                .is_some()
        );
        assert_eq!(w.territory.holder(SOUTH), Side::Attacker, "seed {seed}");
        let (_, next, staging) = run.massing()[1];
        assert_eq!(next, REAR, "seed {seed}");
        assert_eq!(staging, w.map.rally_point(SOUTH));
        assert!(run.rejected.is_empty(), "{:?}", run.rejected);
    }
}

/// Attacker squads holding a zone (the staging zone's reserve).
fn held(w: &World) -> usize {
    w.forces
        .squads
        .iter()
        .filter(|(_, s)| s.side == Side::Attacker && matches!(s.order, SquadOrder::HoldZone { .. }))
        .count()
}

#[test]
fn a_target_cut_off_while_the_push_gathers_is_dropped() {
    let wave = [("rifle_squad", 3), ("apc", 1)];
    let seeds = seeds_targeting(NORTH, 3, &wave);
    assert_ne!(seeds.len(), 0);
    for seed in seeds {
        let mut w = world(seed, &wave, 2, &[]);
        let mut run = Run::default();
        for _ in 0..10 * TICKS_PER_SECOND {
            tick(&mut w, &mut run, &[]);
        }
        assert_eq!(run.massing().len(), 1);
        let blown = w.clock.0;
        let blow = Command::new(Order::DebugDemolish {
            target: NORTH_BRIDGE,
        });
        tick(&mut w, &mut run, &[blow]);
        let north = w.map.rally_point(NORTH);
        for _ in 0..120 * TICKS_PER_SECOND {
            tick(&mut w, &mut run, &[]);
            let toward_north = w
                .forces
                .squads
                .iter()
                .any(|(_, s)| s.order == SquadOrder::Assault { to: north });
            assert!(!toward_north, "seed {seed}");
        }
        let (t, sector, _) = run.massing()[1];
        assert_eq!(sector, SOUTH, "seed {seed}");
        assert!(t - blown <= TICKS_PER_SECOND, "seed {seed}: {blown} → {t}");
        assert!(run.rejected.is_empty(), "{:?}", run.rejected);
    }
}
