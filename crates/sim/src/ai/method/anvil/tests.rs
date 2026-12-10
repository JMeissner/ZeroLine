//! *Hammer and anvil* on the two-axis map: the anvil fixes one crossing from the east
//! bank, never going in, while the hammer masses on the other and goes in.

use crate::ai::scenario::{Log, NORTH, SECOND, SOUTH, attackers, efforts, run_until, world};
use crate::ai::{Effort, Report};
use crate::content::MethodDef;
use crate::forces::SquadOrder;

fn pin(c: &mut crate::content::ContentDef) {
    let d = c
        .doctrines
        .iter_mut()
        .find(|d| d.id == "steamroller")
        .unwrap();
    d.method = MethodDef::PinAndFlank { anvil: 0.3 };
}

#[test]
fn the_anvil_fixes_the_other_crossing_and_never_goes_in() {
    let mut w = world("steamroller", &[&[("rifle_squad", 6)]], 600.0, pin).build();
    let mut log = Log::default();
    run_until(&mut w, &mut log, 2 * SECOND, |_, _| false);
    let fixing = log.of(|r| match r {
        Report::Fixing { sector } => Some(*sector),
        _ => None,
    });
    let massing = log.massing();
    assert_eq!((fixing.len(), massing.len()), (1, 1), "{:?}", log.reports);
    let (anvil, hammer) = (fixing[0].1, massing[0].1);
    assert_ne!(anvil, hammer);
    assert!([NORTH, SOUTH].contains(&anvil) && [NORTH, SOUTH].contains(&hammer));
    // Two of the six (0.3 × 6, rounded) hold a firing line on the east bank.
    let Effort::Fixing { squads, line, .. } = efforts(&w)[1].clone() else {
        panic!("{:?}", efforts(&w));
    };
    assert_eq!(squads.len(), 2);
    assert!(line.x > 204.0, "on the east bank: {line:?}");
    // The hammer goes in; the anvil doesn't.
    let launched = |_: &crate::world::World, l: &Log| !l.attacking().is_empty();
    assert!(
        run_until(&mut w, &mut log, 200 * SECOND, launched),
        "{:?}",
        log.reports
    );
    run_until(&mut w, &mut log, 10 * SECOND, |_, _| false);
    for (squad, _, order) in attackers(&w) {
        if squads.contains(&squad) {
            assert!(matches!(order, SquadOrder::HoldZone { .. }), "{order:?}");
        }
    }
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}
