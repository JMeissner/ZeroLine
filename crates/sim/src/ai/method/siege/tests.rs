//! *Siege* on the two-axis map: the push gathers, moves up to a firing line and holds it
//! until the target cracks or `max` passes, then goes in from the line; an empty target it
//! goes into as soon as it stands on the line.

use crate::ai::scenario::{Log, SECOND, efforts, run_until, world};
use crate::ai::{Effort, Report};
use crate::content::MethodDef;
use crate::forces::{Side, SquadOrder};
use crate::testing::at;

fn siege(c: &mut crate::content::ContentDef) {
    let d = c
        .doctrines
        .iter_mut()
        .find(|d| d.id == "steamroller")
        .unwrap();
    // Nothing cracks it: it goes in after 30 s.
    d.method = MethodDef::Siege {
        cracked: 0.0,
        max: 30.0,
    };
}

fn sieged_at(log: &Log) -> Option<u32> {
    log.of(|r| matches!(r, Report::Sieging { .. }).then_some(()))
        .first()
        .map(|&(t, ())| t)
}

#[test]
fn it_besieges_a_held_crossing_until_max_then_goes_in_from_its_line() {
    // Rifles at the west end of both bridges.
    let mut w = world("steamroller", &[&[("rifle_squad", 4)]], 600.0, siege)
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &[at(180.0, 48.0), at(180.0, 52.0)],
        )
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &[at(180.0, 348.0), at(180.0, 352.0)],
        )
        .build();
    let mut log = Log::default();
    let sieging = |_: &crate::world::World, l: &Log| sieged_at(l).is_some();
    assert!(
        run_until(&mut w, &mut log, 300 * SECOND, sieging),
        "{:?}",
        log.reports
    );
    let Effort::Sieging { target, line, .. } = efforts(&w)[0].clone() else {
        panic!("{:?}", efforts(&w));
    };
    assert_eq!(target, log.massing()[0].1);
    // The line is out from the staging point toward the target, on the east bank.
    assert!(line.x < 324.0 && line.x > 204.0, "{line:?}");
    let launched = |_: &crate::world::World, l: &Log| !l.attacking().is_empty();
    assert!(
        run_until(&mut w, &mut log, 60 * SECOND, launched),
        "{:?}",
        log.reports
    );
    let (attack_at, attacked) = log.attacking()[0];
    assert_eq!(attacked, target);
    assert!(attack_at - sieged_at(&log).unwrap() >= 30 * SECOND);
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}

#[test]
fn an_empty_target_it_goes_into_once_it_stands_on_its_line() {
    let patient = |c: &mut crate::content::ContentDef| {
        siege(c);
        let d = c
            .doctrines
            .iter_mut()
            .find(|d| d.id == "steamroller")
            .unwrap();
        d.method = MethodDef::Siege {
            cracked: 0.0,
            max: 300.0,
        };
    };
    let mut w = world("steamroller", &[&[("rifle_squad", 4)]], 600.0, patient).build();
    let mut log = Log::default();
    let launched = |_: &crate::world::World, l: &Log| !l.attacking().is_empty();
    assert!(
        run_until(&mut w, &mut log, 500 * SECOND, launched),
        "{:?}",
        log.reports
    );
    // About 96 m to walk to the line, then straight in: well before `max`.
    let (attack_at, _) = log.attacking()[0];
    assert!(
        attack_at - sieged_at(&log).unwrap() < 150 * SECOND,
        "{:?}",
        log.reports
    );
}
