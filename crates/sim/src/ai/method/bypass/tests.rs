//! *Armored thrust* on the two-axis map: everyone gathers together; at the launch the
//! tanks race past the crossing to the rear, the rifles go into the crossing.

use crate::ai::scenario::{Log, REAR, SECOND, attackers, efforts, run_until, world};
use crate::ai::{Effort, Report};
use crate::content::MethodDef;
use crate::forces::SquadOrder;

fn thrust(c: &mut crate::content::ContentDef) {
    let d = c
        .doctrines
        .iter_mut()
        .find(|d| d.id == "steamroller")
        .unwrap();
    d.method = MethodDef::Bypass;
}

#[test]
fn at_the_launch_the_tanks_race_past_the_target_and_the_rifles_go_in() {
    let wave: &[(&str, u32)] = &[("tank", 2), ("rifle_squad", 4)];
    let mut w = world("steamroller", &[wave], 600.0, thrust).build();
    let mut log = Log::default();
    let launched = |_: &crate::world::World, l: &Log| !l.attacking().is_empty();
    assert!(
        run_until(&mut w, &mut log, 200 * SECOND, launched),
        "{:?}",
        log.reports
    );
    let massing = log.of(|r| match r {
        Report::Massing { sector, armor, .. } => Some((*sector, *armor)),
        _ => None,
    });
    let (target, armor) = massing[0].1;
    assert!(armor, "the tell: armor massing");
    let bypassing = log.of(|r| match r {
        Report::Bypassing { sector } => Some(*sector),
        _ => None,
    });
    assert_eq!(
        bypassing.iter().map(|&(_, s)| s).collect::<Vec<_>>(),
        vec![REAR]
    );
    let Effort::Thrusting { squads, .. } = efforts(&w)[1].clone() else {
        panic!("{:?}", efforts(&w));
    };
    assert_eq!(squads.len(), 2);
    let (rear, front) = (w.map.rally_point(REAR), w.map.rally_point(target));
    for (squad, unit, order) in attackers(&w) {
        if unit == "tank" {
            assert!(squads.contains(&squad));
            assert_eq!(order, SquadOrder::Assault { to: rear });
        } else if order != (SquadOrder::Assault { to: front }) {
            // The reserve waits in the staging zone.
            assert!(matches!(order, SquadOrder::HoldZone { .. }), "{order:?}");
        }
    }
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}
