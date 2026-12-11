//! M8 on River town, in code: the shipped mission's *Steamroller* telegraphs its first push,
//! never issues a command it isn't allowed to, and plays the same way every time for a seed.
//! Shipped content, map, mission and defense; only the public API. (The many-seed numbers
//! come from `harness battle`, plan M8 Step 10.)

use sim::ai::{Intel, Report};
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

fn defense() -> Vec<ScheduledCommand> {
    serde_json::from_str(include_str!(
        "../../../content/missions/river-town.defense.json"
    ))
    .unwrap()
}

fn sector(s: &Sim, name: &str) -> SectorId {
    s.map()
        .sectors
        .iter()
        .find(|(_, sec)| sec.name == name)
        .unwrap()
        .0
}

#[test]
fn the_first_push_is_telegraphed() {
    let mut s = Sim::new(&content(), &map(), &mission(), SEED).unwrap();
    let log = defense();
    let staging_min = {
        let c = s.content();
        c.doctrine(c.doctrine_id("steamroller").unwrap())
            .timing
            .staging_min
            .0
    };
    let mut arrived = None;
    let mut massing: Option<(u32, SectorId)> = None;
    let mut attacking: Option<(u32, SectorId)> = None;
    while attacking.is_none() && s.tick().0 < 600 + 300 * TICKS_PER_SECOND {
        let t = s.tick().0;
        for e in s.step(&due(&log, t)).events {
            match e {
                PresentationEvent::WaveArrived { wave: 0 } => arrived = Some(t),
                PresentationEvent::Intel {
                    report: Report::Massing { sector, .. },
                } if massing.is_none() => massing = Some((t, sector)),
                PresentationEvent::Intel {
                    report: Report::Attacking { sector },
                } => attacking = Some((t, sector)),
                _ => {}
            }
        }
        // In between, the snapshot's intel shows the gathering, in both views.
        if let Some((_, sector)) = massing
            && attacking.is_none()
        {
            for side in Side::BOTH {
                let intel = s.snapshot(View::of(side)).intel();
                assert!(
                    matches!(intel, Intel::Massing { sector: m, .. } if m == sector),
                    "{intel:?}"
                );
            }
        }
    }
    let arrived = arrived.expect("the first wave");
    let (m, target) = massing.expect("a Massing");
    assert!(m - arrived <= 10 * TICKS_PER_SECOND, "{arrived} → {m}");
    // A west-bank sector that borders the east.
    let crossings = [
        sector(&s, "North crossing"),
        sector(&s, "Old town"),
        sector(&s, "Mill quarter"),
    ];
    assert!(crossings.contains(&target), "{target:?}");
    let (a, attacked) = attacking.expect("the push goes in");
    assert_eq!(attacked, target);
    assert!(a - m >= staging_min, "{m} → {a}");
}

#[test]
fn the_commander_never_errs_and_plays_the_same_for_a_seed() {
    let log = defense();
    let run = || {
        let mut s = Sim::new(&content(), &map(), &mission(), SEED).unwrap();
        let mut rejected = Vec::new();
        let mut reports = 0;
        let hashes: Vec<u64> = (0..6000)
            .map(|_| {
                for e in s.step(&due(&log, s.tick().0)).events {
                    match e {
                        PresentationEvent::CommanderRejected { reason, command } => {
                            rejected.push(format!("{reason}: {command:?}"));
                        }
                        PresentationEvent::Intel { .. } => reports += 1,
                        _ => {}
                    }
                }
                s.state_hash()
            })
            .collect();
        (hashes, rejected, reports)
    };
    // Two independent battles: play them at once.
    let ((a, rejected, reports), (b, _, _)) = std::thread::scope(|scope| {
        let other = scope.spawn(run);
        (run(), other.join().unwrap())
    });
    assert!(rejected.is_empty(), "{rejected:?}");
    assert!(reports >= 2, "{reports}");
    assert_eq!(a, b);
}
