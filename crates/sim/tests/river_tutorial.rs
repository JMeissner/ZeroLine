//! The tutorial's mission gives its lessons on cue (plan M12, Step 1): at the script's seed
//! (`content/tutorial.json`), with the defense the locked prep steps place and the commands a
//! player following the cards roughly sends, the enemy reports a gathering, pins a squad of
//! the player's, takes a sector, and the mission resolves by the objective's end. Shipped
//! content, map and mission; only the public API.

use sim::ai::Report;
use sim::behavior::SquadStatus;
use sim::forces::Side;
use sim::orders::due;
use sim::setup::Defense;
use sim::{
    ContentDef, MapDef, MissionSetup, PresentationEvent, ScheduledCommand, Sim, Start, View,
};

const TICKS_PER_SECOND: u32 = 20;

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

/// The tutorial's mission with the scripted defense placed, as the client's prep steps
/// leave it.
fn mission() -> MissionSetup {
    let mut setup: MissionSetup = serde_json::from_str(include_str!(
        "../../../content/missions/river-town-tutorial.json"
    ))
    .unwrap();
    let defense: Defense = serde_json::from_str(include_str!(
        "../../../content/missions/river-town-tutorial.defense.json"
    ))
    .unwrap();
    match &mut setup.start {
        Start::Prep(prep) => prep.defense = defense,
        Start::Assault { .. } => panic!("the tutorial starts in prep"),
    }
    setup
}

fn commands() -> Vec<ScheduledCommand> {
    serde_json::from_str(include_str!(
        "../../../content/missions/river-town-tutorial.commands.json"
    ))
    .unwrap()
}

/// The script's seed, from `content/tutorial.json`.
fn seed() -> u64 {
    let script: serde_json::Value =
        serde_json::from_str(include_str!("../../../content/tutorial.json")).unwrap();
    script["seed"].as_u64().expect("tutorial.json: seed")
}

/// When each lesson's moment came, in seconds of the assault.
#[derive(Debug, Default)]
struct Cues {
    massing: Option<f64>,
    pinned: Option<f64>,
    taken: Option<f64>,
    resolved: Option<f64>,
}

fn play() -> Cues {
    let mut sim = Sim::new(&content(), &map(), &mission(), seed()).unwrap();
    let log = commands();
    let mut cues = Cues::default();
    let mut since = None;
    for _ in 0..(30 + 300 + 5) * TICKS_PER_SECOND {
        let out = sim.step(&due(&log, sim.tick().0));
        let tick = sim.tick().0;
        let at = |since: Option<u32>| {
            since.map_or(0.0, |s| f64::from(tick - s) / f64::from(TICKS_PER_SECOND))
        };
        for e in &out.events {
            match e {
                PresentationEvent::AssaultStarted => since = Some(tick),
                PresentationEvent::Intel {
                    report: Report::Massing { .. },
                } => {
                    cues.massing.get_or_insert(at(since));
                }
                PresentationEvent::SectorTaken {
                    by: Side::Attacker, ..
                } => {
                    cues.taken.get_or_insert(at(since));
                }
                PresentationEvent::MissionResolved { .. } => {
                    cues.resolved.get_or_insert(at(since));
                }
                _ => {}
            }
        }
        if cues.pinned.is_none() && since.is_some() {
            let pinned = sim
                .snapshot(View::of(Side::Defender))
                .squads()
                .any(|s| s.side == Side::Defender as u8 && s.status == SquadStatus::Pinned);
            if pinned {
                cues.pinned = Some(at(since));
            }
        }
        if cues.resolved.is_some() {
            break;
        }
    }
    cues
}

#[test]
fn the_tutorial_gives_its_lessons_on_cue() {
    let cues = play();
    let massing = cues.massing.expect("no massing report");
    let pinned = cues.pinned.expect("no squad of the player's pinned");
    let taken = cues.taken.expect("no sector taken");
    let resolved = cues.resolved.expect("unresolved");
    assert!(massing < 60.0, "{cues:?}");
    assert!(pinned < 150.0, "{cues:?}");
    assert!(taken < 220.0, "{cues:?}");
    assert!(resolved <= 300.0, "{cues:?}");
}
