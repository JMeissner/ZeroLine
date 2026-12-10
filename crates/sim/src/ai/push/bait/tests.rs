//! The *Cooldown hunter*'s bait on the two-axis map: a showy share goes in first; the rest
//! launch when the defender's barrage lands on them, or after `wait`.

use crate::ai::Report;
use crate::ai::scenario::{Log, SECOND, run_until, world};
use crate::content::BaitDef;
use crate::forces::Side;
use crate::orders::{Command, Order, Target};
use crate::testing::step;
use crate::world::World;

fn hunter(wait: f32) -> impl FnOnce(&mut crate::content::ContentDef) {
    move |c| {
        let d = c
            .doctrines
            .iter_mut()
            .find(|d| d.id == "steamroller")
            .unwrap();
        d.timing.bait = Some(BaitDef { share: 0.3, wait });
        d.support.bombard = None;
    }
}

fn baited(log: &Log) -> Option<u32> {
    log.of(|r| matches!(r, Report::Probing { .. }).then_some(()))
        .first()
        .map(|&(t, ())| t)
}

#[test]
fn the_rest_wait_for_the_bait_then_go_in_after_wait() {
    let mut w = world("steamroller", &[&[("rifle_squad", 6)]], 600.0, hunter(20.0)).build();
    let mut log = Log::default();
    let launched = |_: &World, l: &Log| !l.attacking().is_empty();
    assert!(
        run_until(&mut w, &mut log, 300 * SECOND, launched),
        "{:?}",
        log.reports
    );
    let sent = baited(&log).expect("a bait");
    let (attack_at, target) = log.attacking()[0];
    assert_eq!(target, log.massing()[0].1);
    assert!(attack_at - sent >= 20 * SECOND, "{:?}", log.reports);
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}

#[test]
fn a_barrage_on_the_bait_launches_the_rest_while_the_guns_reload() {
    let mut w = world(
        "steamroller",
        &[&[("rifle_squad", 6)]],
        600.0,
        hunter(120.0),
    )
    .abilities(Side::Defender, &["artillery_barrage"], (10, 5.0, 10))
    .structure("artillery_gun", Side::Defender, 0, 0)
    .build();
    let mut log = Log::default();
    let sent = |_: &World, l: &Log| baited(l).is_some();
    assert!(
        run_until(&mut w, &mut log, 300 * SECOND, sent),
        "{:?}",
        log.reports
    );
    // The defender shells the gathering.
    let (_, staging) = log.of(|r| match r {
        Report::Massing { at, .. } => Some(*at),
        _ => None,
    })[0];
    let cast = Command::new(Order::UseAbility {
        ability: w.content.ability_id("artillery_barrage").unwrap(),
        target: Target::Point { at: staging },
    });
    step(&mut w, &[cast]);
    let launched = |_: &World, l: &Log| !l.attacking().is_empty();
    assert!(
        run_until(&mut w, &mut log, 60 * SECOND, launched),
        "{:?}",
        log.reports
    );
    let (attack_at, _) = log.attacking()[0];
    assert!(
        attack_at - baited(&log).unwrap() < 60 * SECOND,
        "{:?}",
        log.reports
    );
}
