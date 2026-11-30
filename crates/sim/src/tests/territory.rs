//! Territory scenarios through the full pipeline (M7's done criterion, in code): sectors
//! fall to soldiers standing in them, shaken squads run to the sector behind, a taken
//! sector becomes the attacker's forward spawn point, blowing the bridge cuts it off,
//! momentum speeds the waves, and a sector retaken early stops the snowball. As with the
//! matchups, the numbers encode the intent: when one fails, tune `content/territory.json`
//! (then the strip), not the test.
//!
//! The strip: 300 × 100 m, three sectors west to east, *Rear* | *Front* | *East*, 100 m
//! each. A wood along the border of *Rear* and *Front* (x = 88–112 m) keeps their fights
//! apart (rifles reach 120 m: in the open, *Rear*'s line would fight *Front*'s battle). A
//! river between *Front* and *East* (x = 196–204 m) with one bridge (y = 46–54 m). The
//! defender holds *Rear* and *Front*, the attacker *East*; one entry at the east edge.

use crate::behavior::SquadState;
use crate::core::ids::{DestructibleId, SectorId, SquadId};
use crate::core::math::{Scalar, Vec2, vec2};
use crate::forces::{Side, SquadOrder, SquadRef};
use crate::orders::{Command, Order, PlayerId};
use crate::output::PresentationEvent;
use crate::territory::{Control, Rally};
use crate::testing::{TestMap, TestWorld, rect, step};
use crate::tests::matchups::line;
use crate::world::World;

const TICKS_PER_SECOND: u32 = 20;
const SEEDS: u64 = 20;
const MID: Scalar = 50.0;
const REAR: SectorId = SectorId(0);
const FRONT: SectorId = SectorId(1);
const BRIDGE: DestructibleId = DestructibleId(0);
/// Where the waves assault: the middle of *Rear*.
const TARGET: Vec2 = Vec2 { x: 50.0, y: MID };
/// *Rear*'s rally point, behind its line.
const REAR_RALLY: Vec2 = Vec2 { x: 30.0, y: MID };

fn strip() -> TestMap {
    let row = format!(
        "{}{}{}~~~~{}",
        ".".repeat(44),
        "T".repeat(12),
        ".".repeat(42),
        ".".repeat(48)
    );
    let sectors = format!("{}{}{}", "R".repeat(50), "F".repeat(50), "E".repeat(50));
    TestMap::rows(&[row.as_str(); 50])
        .sectors(&[sectors.as_str(); 50])
        .bridge("Bridge", rect(96, 23, 8, 4))
        .entry("East", vec2(298.0, MID))
        .rally('R', REAR_RALLY)
}

/// The strip with the attacker holding *East*, the shipped content, these defenders
/// (holding), and waves every `interval` s, wave `i` of `waves[i]` rifle squads
/// assaulting `TARGET`.
fn world(seed: u64, defenders: &[(&str, Vec<Vec2>)], interval: Scalar, waves: &[u32]) -> World {
    let assault = SquadOrder::Assault { to: TARGET };
    let groups: Vec<[(&str, u32, SquadOrder); 1]> = waves
        .iter()
        .map(|&n| [("rifle_squad", n, assault)])
        .collect();
    let list: Vec<&[(&str, u32, SquadOrder)]> = groups.iter().map(|g| &g[..]).collect();
    let mut t = TestWorld::shipped()
        .seed(seed)
        .map(strip())
        .attacker_holds(&['E'])
        .waves(interval, &list);
    for (unit, at) in defenders {
        t = t.squad(unit, Side::Defender, SquadOrder::Hold, at);
    }
    t.build()
}

mod snowball;

/// `establish`, in ticks.
fn establish() -> u32 {
    crate::testing::shipped_content().territory().establish.0
}

/// Ticks until `sector` changes hands, at most `seconds`.
fn ticks_to_take(w: &mut World, sector: SectorId, seconds: u32) -> Option<u32> {
    let before = w.territory.holder(sector);
    (1..=seconds * TICKS_PER_SECOND).find(|_| {
        step(w, &[]);
        w.territory.holder(sector) != before
    })
}

#[test]
fn an_empty_sector_falls_in_20_seconds_and_a_garrison_holds_it_until_outnumbered() {
    // Two rifle squads standing in an empty Front.
    let attackers = |t: TestWorld| {
        t.squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &line(180.0, 30.0, 10),
        )
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &line(180.0, 70.0, 10),
        )
    };
    let base = || {
        TestWorld::shipped()
            .map(strip().building("House", rect(64, 22, 5, 5), 12))
            .attacker_holds(&['E'])
    };
    let mut empty = attackers(base()).build();
    let ticks = ticks_to_take(&mut empty, FRONT, 60).expect("taken");
    assert!((399..=402).contains(&ticks), "{ticks} ticks");

    // The same, with a rifle squad garrisoning a house in Front, 50 m away.
    let mut held = 0;
    for seed in 1..=5 {
        let mut w = attackers(base().seed(seed))
            .squad(
                "rifle_squad",
                Side::Defender,
                SquadOrder::Garrison {
                    building: DestructibleId(1),
                },
                &line(130.0, MID, 10),
            )
            .build();
        let mut fell = None;
        for tick in 0..240 * TICKS_PER_SECOND {
            let before = w.territory.control(FRONT).capture;
            step(&mut w, &[]);
            let p = w.territory.presence(FRONT);
            if w.territory.holder(FRONT) == Side::Attacker {
                fell = Some(tick);
                break;
            }
            // While the garrison holds a third of the attackers or more, nothing moves.
            if p.defender > 0 && 3 * p.defender > p.attacker {
                assert!(w.territory.control(FRONT).capture <= before + 1e-6);
            }
        }
        held += u32::from(fell.is_none_or(|t| t > ticks + 200));
    }
    assert!(
        held >= 4,
        "the garrison held the sector longer in {held} of 5"
    );
}

#[test]
fn a_broken_line_runs_to_the_sector_behind() {
    let mut picks = Vec::new();
    for seed in 1..=10 {
        // A rifle squad holding Front; three assault it from the bridge.
        let assault = SquadOrder::Assault {
            to: vec2(120.0, MID),
        };
        let mut t = TestWorld::shipped()
            .seed(seed)
            .map(strip())
            .attacker_holds(&['E'])
            .squad(
                "rifle_squad",
                Side::Defender,
                SquadOrder::Hold,
                &line(150.0, MID, 10),
            );
        for y in [35.0, 50.0, 65.0] {
            t = t.squad("rifle_squad", Side::Attacker, assault, &line(190.0, y, 10));
        }
        let mut w = t.build();
        let defender = w.forces.squads.iter().next().unwrap().0;
        for _ in 0..120 * TICKS_PER_SECOND {
            step(&mut w, &[]);
            let Some(squad) = w.forces.squads.get(defender) else {
                break;
            };
            if let Some(to) = squad.state.rally() {
                picks.push(to);
            }
        }
    }
    assert!(picks.len() > 100, "the line broke in too few seeds");
    // Front is contested while it runs, and taken after: Rear's rally point every tick.
    assert!(picks.iter().all(|&p| p == Rally::Sector(REAR)), "{picks:?}");
}

#[test]
fn a_shaken_squad_rallies_three_times_faster_in_supply_than_cut_off() {
    // An attacker squad routed in Front, which the attacker holds; nobody shoots at it.
    let rally_ticks = |cut: bool| {
        let mut w = TestWorld::shipped()
            .map(strip())
            .attacker_holds(&['E'])
            .squad(
                "rifle_squad",
                Side::Attacker,
                SquadOrder::Hold,
                &line(150.0, MID, 10),
            )
            .build();
        let taken = Control {
            holder: Side::Attacker,
            since: crate::core::clock::Tick(0),
            capture: 0.0,
        };
        w.territory.set(FRONT, taken, 0.0);
        if cut {
            w.events
                .demolish
                .push(crate::core::events::Demolish { target: BRIDGE });
            step(&mut w, &[]);
        }
        let squad = w.forces.squads.iter().next().unwrap().0;
        let s = w.forces.squads.get_mut(squad).unwrap();
        s.morale = 0.1;
        s.state = SquadState::Routed {
            since: w.clock,
            to: Rally::Sector(FRONT),
        };
        crate::testing::refresh(&mut w);
        (1..=120 * TICKS_PER_SECOND)
            .find(|_| {
                step(&mut w, &[]);
                !w.forces.squads.get(squad).unwrap().state.shaken()
            })
            .expect("it rallied")
    };
    let (supplied, cut) = (rally_ticks(false), rally_ticks(true));
    #[allow(clippy::cast_precision_loss)]
    let ratio = supplied as Scalar / cut as Scalar;
    assert!((0.25..=0.45).contains(&ratio), "{supplied} vs {cut} ticks");
}
