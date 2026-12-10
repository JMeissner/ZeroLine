//! The commander's drone and air strike on the two-axis map.

use crate::ai::scenario::{NORTH, SECOND, SOUTH, world};
use crate::content::{BombardDef, ContentDef, DroneDef};
use crate::forces::{Side, SquadOrder};
use crate::orders::Target;
use crate::output::PresentationEvent;
use crate::testing::{at, step};
use crate::world::World;

/// The attacker's strikes called within `ticks`: the ability's id and its target.
fn strikes(w: &mut World, ticks: u32) -> Vec<(String, Target)> {
    let mut out = Vec::new();
    for _ in 0..ticks {
        let called = step(w, &[]).events.iter().any(|e| {
            matches!(
                e,
                PresentationEvent::StrikeCalled {
                    side: Side::Attacker,
                    ..
                }
            )
        });
        if called
            && let Some((_, s)) = w
                .abilities
                .strikes()
                .filter(|(_, s)| s.side == Side::Attacker)
                .max_by_key(|(_, s)| s.cast.0)
        {
            out.push((w.content.ability(s.ability).id.clone(), s.target));
        }
    }
    out
}

#[test]
fn the_drone_looks_at_a_crossing_it_has_never_seen() {
    let drone = |c: &mut ContentDef| {
        let d = c
            .doctrines
            .iter_mut()
            .find(|d| d.id == "steamroller")
            .unwrap();
        d.support.bombard = None;
        d.support.drone = Some(DroneDef {
            ability: "recon_drone".into(),
            stale: 60.0,
        });
    };
    let mut w = world("steamroller", &[&[("rifle_squad", 2)]], 600.0, drone)
        .abilities(Side::Attacker, &["recon_drone"], (10, 5.0, 10))
        .structure("drone_station", Side::Attacker, 170, 100)
        .build();
    let cast = strikes(&mut w, 3 * SECOND);
    assert_eq!(cast.len(), 1, "{cast:?}");
    let (id, Target::Point { at }) = &cast[0] else {
        panic!("{cast:?}");
    };
    assert_eq!(id, "recon_drone");
    assert!([NORTH, SOUTH].contains(&w.map.sectors.sector_at(*at)));
}

#[test]
fn the_air_strike_runs_along_what_it_sees_in_its_target_from_its_own_side() {
    let air = |c: &mut ContentDef| {
        let d = c
            .doctrines
            .iter_mut()
            .find(|d| d.id == "steamroller")
            .unwrap();
        d.support.bombard = None;
        d.support.air_strike = Some(BombardDef {
            ability: "air_strike".into(),
            min: 3,
            clear: 1.5,
        });
    };
    // Defenders in a row at the west end of both bridges, along the way a run from the
    // staging points would fly, in sight of them.
    let line = |y: f32| [180.0, 184.0, 188.0, 192.0].map(|x| at(x, y)).to_vec();
    // The plane comes from an air entry off the east edge.
    let map = crate::testing::two_axis('=').air_entry("East air", at(359.0, 200.0));
    let mut w = world("steamroller", &[&[("rifle_squad", 3)]], 600.0, air)
        .map(map)
        .abilities(Side::Attacker, &["air_strike"], (10, 5.0, 10))
        .structure("air_control_post", Side::Attacker, 170, 100)
        .squad("rifle_squad", Side::Defender, SquadOrder::Hold, &line(50.0))
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &line(350.0),
        )
        .build();
    let cast = strikes(&mut w, 200 * SECOND);
    let Some((id, Target::Line { from, toward })) = cast.first() else {
        panic!("{cast:?}");
    };
    assert_eq!(id, "air_strike");
    // Flown from the east bank, where its squads are, westward over the bridge's end.
    assert!(toward.x < from.x, "{from:?} → {toward:?}");
    assert!(
        f32::midpoint(from.x, toward.x) < 204.0,
        "{from:?} → {toward:?}"
    );
}

#[test]
fn without_an_air_entry_it_never_asks_for_an_air_strike() {
    let air = |c: &mut ContentDef| {
        let d = c
            .doctrines
            .iter_mut()
            .find(|d| d.id == "steamroller")
            .unwrap();
        d.support.bombard = None;
        d.support.air_strike = Some(BombardDef {
            ability: "air_strike".into(),
            min: 1,
            clear: 1.5,
        });
    };
    let line = |y: f32| [180.0, 184.0, 188.0, 192.0].map(|x| at(x, y)).to_vec();
    let mut w = world("steamroller", &[&[("rifle_squad", 3)]], 600.0, air)
        .abilities(Side::Attacker, &["air_strike"], (10, 5.0, 10))
        .structure("air_control_post", Side::Attacker, 170, 100)
        .squad("rifle_squad", Side::Defender, SquadOrder::Hold, &line(50.0))
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &line(350.0),
        )
        .build();
    let mut log = crate::ai::scenario::Log::default();
    crate::ai::scenario::run_until(&mut w, &mut log, 150 * SECOND, |_, _| false);
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}
