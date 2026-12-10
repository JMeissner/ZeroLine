//! *Broad front* on the two-axis map: a push on both crossings at once, no reserve, and the
//! next wave straight into the attack that got furthest.

use crate::ai::Report;
use crate::ai::scenario::{Log, NORTH, SECOND, SOUTH, attackers, efforts, run_until, world};
use crate::content::MethodDef;
use crate::forces::SquadOrder;

fn broad(c: &mut crate::content::ContentDef) {
    let d = c
        .doctrines
        .iter_mut()
        .find(|d| d.id == "broad_front")
        .unwrap();
    d.method = MethodDef::Broad { most: 4 };
    d.push.reserve = 0.0;
}

#[test]
fn it_masses_on_every_crossing_at_once_and_holds_nothing_back() {
    let mut w = world("broad_front", &[&[("rifle_squad", 6)]], 600.0, broad).build();
    let mut log = Log::default();
    run_until(&mut w, &mut log, 2 * SECOND, |_, _| false);
    let mut massed: Vec<_> = log.massing().iter().map(|&(_, s)| s).collect();
    massed.sort_unstable();
    assert_eq!(massed, vec![NORTH, SOUTH], "{:?}", log.reports);
    assert_eq!(efforts(&w).len(), 2);
    // Both go in, everyone with them.
    let both = |_: &crate::world::World, l: &Log| l.attacking().len() >= 2;
    assert!(
        run_until(&mut w, &mut log, 200 * SECOND, both),
        "{:?}",
        log.reports
    );
    let held = attackers(&w)
        .iter()
        .filter(|(_, _, o)| matches!(o, SquadOrder::HoldZone { .. }))
        .count();
    assert_eq!(held, 0, "{:?}", attackers(&w));
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}

#[test]
fn the_next_wave_goes_straight_into_an_attack() {
    let waves: &[&[(&str, u32)]] = &[&[("rifle_squad", 4)], &[("rifle_squad", 2)]];
    let mut w = world("broad_front", waves, 60.0, broad).build();
    let mut log = Log::default();
    let both = |_: &crate::world::World, l: &Log| l.attacking().len() >= 2;
    assert!(
        run_until(&mut w, &mut log, 120 * SECOND, both),
        "{:?}",
        log.reports
    );
    // The second wave arrives, then is sent in.
    run_until(&mut w, &mut log, 70 * SECOND, |_, _| false);
    let goals: Vec<_> = [NORTH, SOUTH].map(|s| w.map.rally_point(s)).to_vec();
    let in_attack = attackers(&w)
        .iter()
        .filter(|(_, _, o)| matches!(o, SquadOrder::Assault { to } if goals.contains(to)))
        .count();
    assert_eq!(in_attack, attackers(&w).len(), "{:?}", attackers(&w));
    assert!(
        !log.reports
            .iter()
            .any(|(_, r)| matches!(r, Report::ReserveCommitted { .. }))
    );
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}
