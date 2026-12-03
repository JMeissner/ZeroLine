//! Snapshot v11's post word: the zone or building an own squad's order holds.

use crate::core::ids::DestructibleId;
use crate::forces::{Side, SquadOrder};
use crate::output::{SquadPost, View};
use crate::testing::{TestMap, TestWorld, at, rect, refresh};
use crate::zones::{Zone, ZoneRef};

#[test]
fn packs_each_squads_post_from_its_order() {
    let mut w = TestWorld::new()
        .map(TestMap::open(30, 20).building("House", rect(12, 6, 4, 4), 6))
        .squad(
            "soldier",
            Side::Defender,
            SquadOrder::Hold,
            &[at(10.0, 10.0)],
        )
        .squad(
            "soldier",
            Side::Defender,
            SquadOrder::Garrison {
                building: DestructibleId(0),
            },
            &[at(20.0, 10.0)],
        )
        .squad(
            "soldier",
            Side::Defender,
            SquadOrder::MoveTo { to: at(30.0, 30.0) },
            &[at(24.0, 30.0)],
        )
        .squad(
            "soldier",
            Side::Attacker,
            SquadOrder::Hold,
            &[at(26.0, 10.0)],
        )
        .build();
    let zone = ZoneRef::of(w.zones.insert(Zone {
        side: Side::Defender,
        area: rect(2, 3, 4, 2),
    }));
    let first = w.forces.squads.iter().next().unwrap().0;
    w.forces.squads.get_mut(first).unwrap().order = SquadOrder::hold_zone(zone);
    // The enemy holds a zone too; that's not the viewer's to know.
    let enemy = w.forces.squads.iter().nth(3).unwrap().0;
    w.forces.squads.get_mut(enemy).unwrap().order = SquadOrder::Garrison {
        building: DestructibleId(0),
    };
    refresh(&mut w);

    let posts = |view| {
        crate::output::snapshot(&w, view)
            .squads()
            .map(|s| s.post)
            .collect::<Vec<_>>()
    };
    let zone_post = SquadPost::Zone { index: zone.index };
    let house = SquadPost::Building { index: 0 };
    assert_eq!(
        posts(View::of(Side::Defender)),
        [zone_post, house, SquadPost::None, SquadPost::None]
    );
    // `All` shows everyone as its own.
    assert_eq!(posts(View::All), [zone_post, house, SquadPost::None, house]);
}
