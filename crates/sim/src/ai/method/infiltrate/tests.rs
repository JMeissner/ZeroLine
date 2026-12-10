//! *Infiltrator* on the two-axis map: small groups, each through its own crossing toward the
//! rear, careful; never a massing.

use crate::ai::scenario::{Log, NORTH, REAR, SECOND, SOUTH, attackers, efforts, run_until, world};
use crate::ai::{Effort, Leg, Report};
use crate::content::MethodDef;
use crate::forces::SquadOrder;

#[test]
fn groups_slip_through_different_crossings_toward_the_rear() {
    let infiltrate = |c: &mut crate::content::ContentDef| {
        let d = c
            .doctrines
            .iter_mut()
            .find(|d| d.id == "steamroller")
            .unwrap();
        d.method = MethodDef::Infiltrate {
            squads: 2,
            groups: 2,
        };
    };
    let mut w = world("steamroller", &[&[("rifle_squad", 6)]], 600.0, infiltrate).build();
    let mut log = Log::default();
    run_until(&mut w, &mut log, 2 * SECOND, |_, _| false);
    let mut through: Vec<_> = log
        .of(|r| match r {
            Report::Infiltrating { through } => Some(*through),
            _ => None,
        })
        .into_iter()
        .map(|(_, s)| s)
        .collect();
    through.sort_unstable();
    assert_eq!(through, vec![NORTH, SOUTH], "{:?}", log.reports);
    assert_eq!(log.massing(), []);
    let Effort::Infiltrating { groups } = efforts(&w)[0].clone() else {
        panic!("{:?}", efforts(&w));
    };
    assert_eq!(groups.len(), 2);
    for g in &groups {
        assert_eq!((g.squads.len(), g.target, g.leg), (2, REAR, Leg::Via));
        assert_eq!(w.map.sectors.sector_at(g.via), g.through);
    }
    // Careful: they advance, they don't assault; two wait for a group of their own.
    let advancing = attackers(&w)
        .iter()
        .filter(|(_, _, o)| matches!(o, SquadOrder::MoveTo { .. } | SquadOrder::HoldZone { .. }))
        .count();
    assert!(advancing >= 4, "{:?}", attackers(&w));
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}
