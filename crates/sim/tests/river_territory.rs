//! M7's done criterion on River town, in code: the mission's starting ground, the first wave
//! at the entries, a breach at North crossing that snowballs (forward spawns, faster waves),
//! and blowing North bridge cutting the bridgehead off. Shipped content, map and missions;
//! only the public API.

use sim::core::ids::{DestructibleId, SectorId};
use sim::core::math::Vec2;
use sim::forces::Side;
use sim::orders::due;
use sim::output::SectorRecord;
use sim::{
    Command, ContentDef, MapDef, MissionSetup, Order, Phase, PlayerId, PresentationEvent,
    ScheduledCommand, Sim, View,
};

const TICKS_PER_SECOND: u32 = 20;
const SEED: u64 = 42;
/// When the defense log starts the assault.
const START: u32 = 600;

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

fn breach() -> MissionSetup {
    serde_json::from_str(include_str!("../../../content/debug/river-breach.json")).unwrap()
}

fn defense() -> Vec<ScheduledCommand> {
    serde_json::from_str(include_str!(
        "../../../content/missions/river-town.defense.json"
    ))
    .unwrap()
}

fn sector(sim: &Sim, name: &str) -> SectorId {
    sim.map()
        .sectors
        .iter()
        .find(|(_, s)| s.name == name)
        .map(|(id, _)| id)
        .unwrap()
}

fn sectors(sim: &Sim, view: View) -> Vec<SectorRecord> {
    sim.snapshot(view).sectors().collect()
}

#[test]
fn the_mission_starts_with_each_bank_held_and_nothing_changes_hands_in_prep() {
    let mut s = Sim::new(&content(), &map(), &mission(), SEED).unwrap();
    let log = defense();
    let west = [
        "West road",
        "North crossing",
        "Old town",
        "Church hill",
        "Mill quarter",
    ];
    let check = |s: &Sim| {
        let records = sectors(s, View::of(Side::Defender));
        assert_eq!(records.len(), 8);
        for (id, sector) in s.map().sectors.iter() {
            let holder = if west.contains(&sector.name.as_str()) {
                Side::Defender
            } else {
                Side::Attacker
            };
            assert_eq!(records[id.index()].holder, holder, "{}", sector.name);
            assert!(records[id.index()].supplied);
            assert!(!records[id.index()].forward);
        }
    };
    check(&s);
    for _ in 0..START {
        let out = s.step(&due(&log, s.tick().0));
        assert!(
            !out.events
                .iter()
                .any(|e| matches!(e, PresentationEvent::SectorTaken { .. }))
        );
    }
    assert_eq!(s.phase(), Phase::Prep);
    check(&s);
    // In prep no wave is coming yet: the countdown starts with the assault.
    let snapshot = s.snapshot(View::of(Side::Defender));
    assert_eq!(snapshot.waves(), (0, 4));
    assert_eq!(snapshot.next_wave(), None);
}

#[test]
fn the_first_wave_arrives_at_the_entries_when_the_assault_starts() {
    let mut s = Sim::new(&content(), &map(), &mission(), SEED).unwrap();
    let log = defense();
    for _ in 0..START {
        s.step(&due(&log, s.tick().0));
    }
    let defenders = s.agent_count();
    let out = s.step(&due(&log, s.tick().0));
    assert!(out.events.contains(&PresentationEvent::AssaultStarted));
    assert!(
        out.events
            .contains(&PresentationEvent::WaveArrived { wave: 0 })
    );
    let content = content();
    let size = |unit: &str| {
        content
            .units
            .iter()
            .find(|u| u.id == unit)
            .unwrap()
            .squad_size
    };
    let first: u32 = mission().attack.waves[0]
        .groups
        .iter()
        .map(|g| g.count * size(&g.unit))
        .sum();
    assert_eq!(s.agent_count(), defenders + first as usize);
    // Every attacker stands near one of the three entries.
    let entries: Vec<Vec2> = s.map().entries.iter().map(|e| e.at).collect();
    let snapshot = s.snapshot(View::All);
    for a in snapshot.agents().filter(|a| a.side == Side::Attacker as u8) {
        assert!(
            entries.iter().any(|e| (a.pos - *e).length() < 80.0),
            "{:?}",
            a.pos
        );
    }
    // The countdown runs: the next wave in 90 s at no momentum.
    let snapshot = s.snapshot(View::of(Side::Defender));
    assert_eq!(snapshot.waves(), (1, 4));
    let next = snapshot.next_wave().unwrap();
    assert!((1799..=1801).contains(&next), "{next}");
}

/// What a breach run saw.
#[derive(Default)]
struct Breach {
    /// When North crossing first fell.
    fell: Option<u32>,
    /// Per wave: the tick it arrived and whether it came out of North crossing.
    waves: Vec<(u32, bool)>,
    /// Whether the snapshot marked North crossing forward at some tick.
    marked_forward: bool,
    /// Whether it was supplied the last time the attacker held it.
    supplied: bool,
}

/// River-breach for `seconds`; with `blow`, North bridge goes up the tick after North
/// crossing falls.
fn run_breach(seconds: u32, blow: bool) -> Breach {
    let mut s = Sim::new(&content(), &map(), &breach(), SEED).unwrap();
    let crossing = sector(&s, "North crossing");
    let rally = s.map().rally_point(crossing);
    let north_bridge = DestructibleId(0);
    let mut b = Breach::default();
    let mut commands = Vec::new();
    for _ in 0..seconds * TICKS_PER_SECOND {
        let before: Vec<_> = s.forces().squads.iter().map(|(id, _)| id).collect();
        let tick = s.tick().0;
        let out = s.step(&commands);
        commands.clear();
        for e in &out.events {
            match *e {
                PresentationEvent::SectorTaken {
                    sector,
                    by: Side::Attacker,
                } if sector == crossing.0 && b.fell.is_none() => {
                    b.fell = Some(tick);
                    if blow {
                        commands.push(Command {
                            player: PlayerId(0),
                            order: Order::DebugDemolish {
                                target: north_bridge,
                            },
                        });
                    }
                }
                PresentationEvent::WaveArrived { .. } => {
                    let forces = s.forces();
                    let new: Vec<Vec2> = forces
                        .agents
                        .iter()
                        .filter(|(_, a)| !before.contains(&a.squad))
                        .map(|(_, a)| a.pos)
                        .collect();
                    let near = new.iter().filter(|p| (**p - rally).length() < 60.0).count();
                    b.waves.push((tick, near * 2 > new.len()));
                }
                _ => {}
            }
        }
        let record = sectors(&s, View::of(Side::Defender))[crossing.index()];
        b.marked_forward |= record.forward;
        if record.holder == Side::Attacker {
            b.supplied = record.supplied;
        }
    }
    b
}

#[test]
fn a_breach_at_north_crossing_snowballs() {
    let b = run_breach(540, false);
    let fell = b.fell.expect("North crossing fell");
    assert!(b.marked_forward, "the snapshot never marked it forward");
    // The waves after it fell (and was established) come out of it, and closer together.
    let after: Vec<&(u32, bool)> = b
        .waves
        .iter()
        .filter(|(t, _)| *t > fell + 60 * 20)
        .collect();
    assert!(!after.is_empty(), "no wave after the fall");
    assert!(after.iter().all(|(_, forward)| *forward), "{:?}", b.waves);
    assert!(!b.waves[0].1, "the first wave comes from the entry");
    let gaps: Vec<u32> = b.waves.windows(2).map(|w| w[1].0 - w[0].0).collect();
    let interval = 60 * TICKS_PER_SECOND;
    assert!(gaps.iter().any(|&g| g < interval - 20), "{gaps:?}");
    assert!(gaps.iter().all(|&g| g <= interval + 1), "{gaps:?}");
}

#[test]
fn blowing_north_bridge_cuts_the_bridgehead_off() {
    let b = run_breach(540, true);
    assert!(b.fell.is_some(), "North crossing fell");
    assert!(!b.supplied);
    assert!(!b.marked_forward);
    assert!(b.waves.iter().all(|(_, forward)| !forward), "{:?}", b.waves);
}

#[test]
fn the_mission_with_its_defense_is_deterministic() {
    let log = defense();
    let ticks = 6000;
    let run = || {
        let mut s = Sim::new(&content(), &map(), &mission(), SEED).unwrap();
        (0..ticks)
            .map(|_| {
                s.step(&due(&log, s.tick().0));
                s.state_hash()
            })
            .collect::<Vec<u64>>()
    };
    // Two independent battles: play them at once.
    let (a, b) = std::thread::scope(|scope| {
        let other = scope.spawn(run);
        (run(), other.join().unwrap())
    });
    assert_eq!(a, b);
}
