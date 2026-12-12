//! The push's anti-air follows it, and never leads it.

use crate::ai::scenario::{Log, SECOND, attackers, efforts, run_until, world};
use crate::ai::{Effort, Push};
use crate::content::ContentDef;
use crate::core::math::Vec2;
use crate::forces::{Side, SquadOrder};
use crate::world::World;

const WAVE: &[(&str, u32)] = &[("rifle_squad", 4), ("flak_tank", 1), ("sam_carrier", 1)];

fn attack(escort: bool) -> World {
    world("steamroller", &[WAVE], 600.0, move |c: &mut ContentDef| {
        if !escort {
            for d in &mut c.doctrines {
                d.push.escort = None;
            }
        }
    })
    .build()
}

/// The orders of the attacker's anti-air.
fn aa(w: &World) -> Vec<SquadOrder> {
    attackers(w)
        .into_iter()
        .filter(|(_, unit, _)| unit == "flak_tank" || unit == "sam_carrier")
        .map(|(.., order)| order)
        .collect()
}

/// The middle of the soldiers of `units` of the attacker.
#[allow(clippy::cast_precision_loss)]
fn middle(w: &World, units: &[&str]) -> Vec2 {
    let mine: Vec<Vec2> = w
        .forces
        .agents
        .iter()
        .filter(|(_, a)| {
            let s = w.forces.squads.get(a.squad).unwrap();
            s.side == Side::Attacker && units.contains(&w.content.unit(s.unit).id.as_str())
        })
        .map(|(_, a)| a.pos)
        .collect();
    mine.iter().fold(Vec2::ZERO, |s, p| s + *p) / mine.len() as f32
}

#[test]
fn the_aa_follows_behind_the_main_body_and_never_assaults() {
    let mut w = attack(true);
    let mut log = Log::default();
    let launched = run_until(&mut w, &mut log, 200 * SECOND, |_, log| {
        !log.attacking().is_empty()
    });
    assert!(launched, "{:?}", log.reports);
    for _ in 0..40 {
        run_until(&mut w, &mut log, SECOND, |_, _| false);
        assert!(
            aa(&w)
                .iter()
                .all(|o| !matches!(o, SquadOrder::Assault { .. })),
            "{:?}",
            aa(&w)
        );
        if !matches!(efforts(&w)[0], Effort::Pushing(Push::Attacking { .. })) {
            break;
        }
    }
    let (riflemen, aa) = (
        middle(&w, &["rifle_squad"]),
        middle(&w, &["flak_tank", "sam_carrier"]),
    );
    // The push goes west.
    assert!(aa.x > riflemen.x + 30.0, "{aa:?} behind {riflemen:?}");
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}

#[test]
fn a_doctrine_without_an_escort_sends_its_aa_in() {
    let mut w = attack(false);
    let mut log = Log::default();
    let launched = run_until(&mut w, &mut log, 200 * SECOND, |_, log| {
        !log.attacking().is_empty()
    });
    assert!(launched);
    run_until(&mut w, &mut log, SECOND, |_, _| false);
    assert!(
        aa(&w)
            .iter()
            .any(|o| matches!(o, SquadOrder::Assault { .. })),
        "{:?}",
        aa(&w)
    );
}

#[test]
fn aa_alone_never_makes_a_push() {
    let mut w = world("steamroller", &[&[("sam_carrier", 2)]], 600.0, |_| {}).build();
    let mut log = Log::default();
    run_until(&mut w, &mut log, 60 * SECOND, |_, _| false);
    assert_eq!(efforts(&w), [Effort::Waiting]);
    assert!(log.reports.is_empty(), "{:?}", log.reports);
}
