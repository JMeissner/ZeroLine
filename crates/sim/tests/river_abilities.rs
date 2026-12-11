//! M9 on River town, in code: the shipped mission's *Steamroller* shells its first push's
//! target and the defender sees it coming; the commander never issues a command it isn't
//! allowed to; and the player's three abilities play the same way every time for a seed.
//! Shipped content, map, mission and logs; only the public API. (The many-seed numbers come
//! from `harness battle`, plan M9 Step 11.)

use sim::ai::Report;
use sim::core::ids::SectorId;
use sim::forces::Side;
use sim::orders::due;
use sim::{ContentDef, MapDef, MissionSetup, PresentationEvent, ScheduledCommand, Sim, View};

const TICKS_PER_SECOND: u32 = 20;
const SEED: u64 = 42;

fn content() -> ContentDef {
    ContentDef {
        units: serde_json::from_str(include_str!("../../../content/units.json")).unwrap(),
        weapons: serde_json::from_str(include_str!("../../../content/weapons.json")).unwrap(),
        movement: serde_json::from_str(include_str!("../../../content/movement.json")).unwrap(),
        combat: serde_json::from_str(include_str!("../../../content/combat.json")).unwrap(),
        behavior: serde_json::from_str(include_str!("../../../content/behavior.json")).unwrap(),
        structures: serde_json::from_str(include_str!("../../../content/structures.json")).unwrap(),
        orders: serde_json::from_str(include_str!("../../../content/orders.json")).unwrap(),
        territory: serde_json::from_str(include_str!("../../../content/territory.json")).unwrap(),
        doctrines: serde_json::from_str(include_str!("../../../content/doctrines.json")).unwrap(),
        abilities: serde_json::from_str(include_str!("../../../content/abilities.json")).unwrap(),
        air: serde_json::from_str(include_str!("../../../content/air.json")).unwrap(),
    }
}

fn map() -> MapDef {
    serde_json::from_str(include_str!("../../../content/maps/river-town.json")).unwrap()
}

fn mission() -> MissionSetup {
    serde_json::from_str(include_str!("../../../content/missions/river-town.json")).unwrap()
}

/// M7's defense.
fn defense() -> Vec<ScheduledCommand> {
    serde_json::from_str(include_str!(
        "../../../content/missions/river-town.defense.json"
    ))
    .unwrap()
}

/// The defense, then a barrage, a drone and an air strike in the assault.
fn abilities() -> Vec<ScheduledCommand> {
    serde_json::from_str(include_str!(
        "../../../content/missions/river-town.abilities.json"
    ))
    .unwrap()
}

#[test]
fn the_enemy_shells_its_first_target_and_the_defender_sees_it_coming() {
    let mut s = Sim::new(&content(), &map(), &mission(), SEED).unwrap();
    let log = defense();
    let mut massing: Option<(u32, SectorId)> = None;
    // The attacker's first strike on the target: when it was called, where, and when the
    // defender's snapshot first showed it.
    let mut called: Option<(u32, SectorId)> = None;
    let mut shown: Option<(u32, u32)> = None;
    let mut first_blast: Option<u32> = None;
    while s.tick().0 < 600 + 240 * TICKS_PER_SECOND && first_blast.is_none() {
        let t = s.tick().0;
        let out = s.step(&due(&log, t));
        for e in &out.events {
            match *e {
                PresentationEvent::Intel {
                    report: Report::Massing { sector, .. },
                } if massing.is_none() => massing = Some((t, sector)),
                PresentationEvent::StrikeCalled {
                    side: Side::Attacker,
                    at,
                    ..
                } if called.is_none() => {
                    called = Some((t, s.map().sectors.sector_at(at)));
                }
                PresentationEvent::Explosion { .. } if called.is_some() => {
                    first_blast.get_or_insert(t);
                }
                _ => {}
            }
        }
        if called.is_some() && shown.is_none() {
            let snapshot = s.snapshot(View::of(Side::Defender));
            if let Some(strike) = snapshot.strikes().find(|r| r.side == Side::Attacker) {
                shown = Some((t, strike.first));
            }
        }
    }
    let (m, target) = massing.expect("a Massing");
    let (c, sector) = called.expect("the enemy shells");
    assert_eq!(sector, target, "the first push's target");
    assert!(c - m <= 90 * TICKS_PER_SECOND, "{m} → {c}");
    let (seen, _) = shown.expect("in the defender's snapshot");
    let blast = first_blast.expect("the shells land");
    assert_eq!(seen, c, "shown from the cast");
    assert!(blast - seen >= 8 * TICKS_PER_SECOND - 1, "{seen} → {blast}");
}

#[test]
fn abilities_on_both_sides_never_err_and_play_the_same_for_a_seed() {
    let log = abilities();
    let run = || {
        let mut s = Sim::new(&content(), &map(), &mission(), SEED).unwrap();
        let mut rejected = Vec::new();
        let mut called = [0; 2];
        let hashes: Vec<u64> = (0..6000)
            .map(|_| {
                for e in s.step(&due(&log, s.tick().0)).events {
                    match e {
                        PresentationEvent::CommanderRejected { reason, command }
                        | PresentationEvent::CommandRejected { reason, command } => {
                            rejected.push(format!("{reason}: {command:?}"));
                        }
                        PresentationEvent::StrikeCalled { side, .. } => called[side as usize] += 1,
                        _ => {}
                    }
                }
                s.state_hash()
            })
            .collect();
        (hashes, rejected, called)
    };
    // Two independent battles: play them at once.
    let ((a, rejected, called), (b, _, _)) = std::thread::scope(|scope| {
        let other = scope.spawn(run);
        (run(), other.join().unwrap())
    });
    assert!(rejected.is_empty(), "{rejected:?}");
    assert_eq!(called[0], 3, "the player's barrage, drone and air strike");
    assert!(called[1] >= 1, "the enemy's artillery");
    assert_eq!(a, b);
}
