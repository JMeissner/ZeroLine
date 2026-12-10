//! Phases and pools, on the two-axis map through the full pipeline: a phase change waits for
//! the running pushes, a pool plays the doctrine that fits, and the radio says so.

use super::*;
use crate::ai::{Commander, Report};
use crate::content::ContentDef;
use crate::core::clock::Duration;
use crate::core::ids::SectorId;
use crate::forces::SquadOrder;
use crate::mission::{CommanderKind, DoctrinePhase, Until};
use crate::output::PresentationEvent;
use crate::testing::{TestWorld, step, two_axis};
use crate::world::World;

const SECOND: u32 = 20;

/// The commander's reports with their ticks, and its rejected commands.
#[derive(Default)]
struct Log {
    reports: Vec<(u32, Report)>,
    rejected: Vec<String>,
}

fn run_until(
    w: &mut World,
    log: &mut Log,
    ticks: u32,
    done: impl Fn(&World, &Log) -> bool,
) -> bool {
    for _ in 0..ticks {
        let tick = w.clock.0;
        for e in step(w, &[]).events {
            match e {
                PresentationEvent::Intel { report } => log.reports.push((tick, report)),
                PresentationEvent::CommanderRejected { reason, command } => {
                    log.rejected.push(format!("{reason}: {command:?}"));
                }
                _ => {}
            }
        }
        if done(w, log) {
            return true;
        }
    }
    false
}

/// The two-axis map, the attacker holding the east bank, one wave of `wave` at the east
/// entry when the assault starts, commanded by `phases` (doctrine ids, each until its
/// condition).
fn world(
    wave: &[(&str, u32)],
    phases: &[(&[&str], Until)],
    tune: impl FnOnce(&mut ContentDef),
) -> World {
    let groups: Vec<(&str, u32, SquadOrder)> = wave
        .iter()
        .map(|&(u, n)| (u, n, SquadOrder::Hold))
        .collect();
    let mut w = TestWorld::shipped()
        .map(two_axis('='))
        .attacker_holds(&['E', 'F'])
        .doctrine("steamroller")
        .tune(tune)
        .waves(600.0, &[&groups])
        .build();
    let phases = phases
        .iter()
        .map(|(ids, until)| DoctrinePhase {
            doctrines: ids
                .iter()
                .map(|id| w.content.doctrine_id(id).expect("a doctrine"))
                .collect(),
            stint: 1,
            until: *until,
        })
        .collect();
    w.mission.commander = CommanderKind::Commanded(phases);
    w.commander = Commander::new(&w.mission, &w.content, &w.map, 7);
    w
}

fn course(w: &World) -> Course {
    match &w.commander {
        Commander::Commanded { doctrine, .. } => doctrine.course(),
        Commander::Scripted => panic!("scripted"),
    }
}

fn changes(log: &Log) -> Vec<(u32, Report)> {
    log.reports
        .iter()
        .copied()
        .filter(|(_, r)| matches!(r, Report::Changing { .. }))
        .collect()
}

#[test]
fn a_phase_change_lets_the_probing_run_out_then_plays_the_next_doctrine() {
    let recon = Until::Time(Duration::from_seconds(10.0));
    let mut w = world(
        &[("rifle_squad", 6)],
        &[(&["recon_in_force"], recon), (&["steamroller"], Until::End)],
        |_| {},
    );
    let mut log = Log::default();
    let changed = |_: &World, l: &Log| !changes(l).is_empty();
    assert!(run_until(&mut w, &mut log, 120 * SECOND, changed));
    let steamroller = w.content.doctrine_id("steamroller").unwrap();
    let (at, change) = changes(&log)[0];
    assert_eq!(
        change,
        Report::Changing {
            doctrine: steamroller,
            tactic: Tactic::Mass,
            why: Why::Plan,
        }
    );
    // It probed first, and struck nothing while it changed: no massing before the change.
    assert!(
        log.reports
            .iter()
            .any(|(_, r)| matches!(r, Report::Probing { .. }))
    );
    assert!(
        !log.reports
            .iter()
            .any(|(t, r)| *t < at && matches!(r, Report::Massing { .. })),
        "{:?}",
        log.reports
    );
    // Then it masses as *Steamroller*.
    let massed = |_: &World, l: &Log| {
        l.reports
            .iter()
            .any(|(t, r)| *t >= at && matches!(r, Report::Massing { .. }))
    };
    assert!(
        run_until(&mut w, &mut log, 10 * SECOND, massed),
        "{:?}",
        log.reports
    );
    assert!(matches!(course(&w), Course::Playing { .. }));
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}

#[test]
fn a_massing_reported_before_a_phase_change_still_goes_in() {
    // *Steamroller* masses at once; its phase ends 2 s in. The push it reported launches
    // and runs out before the next doctrine starts.
    let soon = Until::Time(Duration::from_seconds(2.0));
    let mut w = world(
        &[("rifle_squad", 3)],
        &[(&["steamroller"], soon), (&["recon_in_force"], Until::End)],
        |c| {
            let s = c
                .doctrines
                .iter_mut()
                .find(|d| d.id == "steamroller")
                .unwrap();
            s.push.attack.max = 20.0;
        },
    );
    let mut log = Log::default();
    let changed = |_: &World, l: &Log| !changes(l).is_empty();
    assert!(
        run_until(&mut w, &mut log, 400 * SECOND, changed),
        "{:?}",
        log.reports
    );
    let (at, _) = changes(&log)[0];
    let massed: Vec<SectorId> = log
        .reports
        .iter()
        .filter_map(|(t, r)| match r {
            Report::Massing { sector, .. } if *t < at => Some(*sector),
            _ => None,
        })
        .collect();
    assert_eq!(massed.len(), 1, "{:?}", log.reports);
    assert!(
        log.reports
            .iter()
            .any(|(t, r)| *t < at
                && matches!(r, Report::Attacking { sector } if *sector == massed[0])),
        "{:?}",
        log.reports
    );
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}

#[test]
fn a_pool_plays_the_doctrine_that_fits_and_says_why() {
    // *Broad front* likes armor; *Steamroller* doesn't care.
    let pool: &[&str] = &["steamroller", "broad_front"];
    let likes_armor = |c: &mut ContentDef| {
        let b = c
            .doctrines
            .iter_mut()
            .find(|d| d.id == "broad_front")
            .unwrap();
        b.fit = crate::content::FitDef {
            armor: 1.0,
            ..Default::default()
        };
        let s = c
            .doctrines
            .iter_mut()
            .find(|d| d.id == "steamroller")
            .unwrap();
        s.fit = crate::content::FitDef {
            base: 0.2,
            ..Default::default()
        };
    };
    let playing = |w: &World| match (course(w), &w.commander) {
        (Course::Playing { why, .. }, Commander::Commanded { doctrine, .. }) => {
            (doctrine.tuning().id.clone(), why)
        }
        (c, _) => panic!("{c:?}"),
    };
    let mut tanks = world(
        &[("tank", 3), ("rifle_squad", 1)],
        &[(pool, Until::End)],
        likes_armor,
    );
    let mut log = Log::default();
    run_until(&mut tanks, &mut log, 2 * SECOND, |_, _| false);
    assert_eq!(playing(&tanks), ("broad_front".into(), Why::Armor));
    let mut rifles = world(&[("rifle_squad", 4)], &[(pool, Until::End)], likes_armor);
    run_until(&mut rifles, &mut log, 2 * SECOND, |_, _| false);
    assert_eq!(playing(&rifles), ("steamroller".into(), Why::Habit));
    // The first pick isn't a change: nothing on the radio.
    assert_eq!(changes(&log), []);
}

#[test]
fn it_picks_the_next_waves_entry_reports_it_and_the_wave_comes_in_there() {
    use crate::testing::at;
    // A second entry on the east bank's north end; the second wave may come in at either.
    let map = two_axis('=').entry("North east", at(358.0, 40.0));
    let mut w = TestWorld::shipped()
        .map(map)
        .attacker_holds(&['E', 'F'])
        .doctrine("steamroller")
        .waves(
            60.0,
            &[
                &[("rifle_squad", 3, SquadOrder::Hold)],
                &[("rifle_squad", 2, SquadOrder::Hold)],
            ],
        )
        .build();
    w.mission.waves[1].groups[0].entries = 0b11;
    let mut log = Log::default();
    let arrived = |w: &World, _: &Log| matches!(w.waves, crate::mission::Waves::Done);
    assert!(
        run_until(&mut w, &mut log, 120 * SECOND, arrived),
        "{:?}",
        log.reports
    );
    let columns: Vec<(u32, u16)> = log
        .reports
        .iter()
        .filter_map(|&(t, r)| match r {
            Report::Column { entry } => Some((t, entry)),
            _ => None,
        })
        .collect();
    assert_eq!(columns.len(), 1, "{:?}", log.reports);
    let (said, entry) = columns[0];
    // Up to 30 s before it arrived (at 60 s).
    assert!((30 * SECOND..=60 * SECOND).contains(&said), "{said}");
    // The second wave's squads arrived at that entry.
    let at = w.map.entries[usize::from(entry)].at;
    let near = w
        .forces
        .squads
        .iter()
        .filter(|(id, s)| {
            s.side == crate::forces::Side::Attacker
                && w.rosters
                    .get(*id)
                    .is_some_and(|r| (r.centroid - at).length() < 40.0)
        })
        .count();
    assert_eq!(near, 2, "the second wave at {at:?}");
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}
