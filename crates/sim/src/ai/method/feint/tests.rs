//! *Feint* on the two-axis map: the decoy masses openly on one crossing; the real push is
//! reported only when the decoy is due, opposite the other, and goes in no sooner than
//! `warning` after.

use crate::ai::Report;
use crate::ai::scenario::{Log, SECOND, run_until, world};
use crate::content::MethodDef;

fn feint(c: &mut crate::content::ContentDef) {
    let d = c
        .doctrines
        .iter_mut()
        .find(|d| d.id == "steamroller")
        .unwrap();
    d.method = MethodDef::Feint {
        decoy: 0.25,
        warning: 25.0,
    };
}

#[test]
fn the_decoy_masses_first_and_the_real_push_is_reported_late_but_in_time() {
    let mut w = world("steamroller", &[&[("rifle_squad", 8)]], 600.0, feint).build();
    let mut log = Log::default();
    let launched = |_: &crate::world::World, l: &Log| !l.attacking().is_empty();
    assert!(
        run_until(&mut w, &mut log, 300 * SECOND, launched),
        "{:?}",
        log.reports
    );
    let massing = log.massing();
    assert_eq!(massing.len(), 2, "{:?}", log.reports);
    let ((decoy_at, decoy), (real_at, real)) = (massing[0], massing[1]);
    assert_ne!(decoy, real);
    assert!(real_at > decoy_at);
    // The decoy fixes its crossing when the real push is reported.
    let fixing = log.of(|r| match r {
        Report::Fixing { sector } => Some(*sector),
        _ => None,
    });
    assert_eq!(fixing, vec![(real_at, decoy)]);
    // The real push goes in, at the soonest `warning` after its report.
    let (attack_at, attacked) = log.attacking()[0];
    assert_eq!(attacked, real);
    assert!(attack_at - real_at >= 25 * SECOND, "{:?}", log.reports);
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}
