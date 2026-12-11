//! M10's done criterion on River town, in code: *Hold the line* resolves with the M7
//! defense, *Delay/demolish* can be won by wiring the three bridges and blowing each once
//! it's wired, the defense reported at the assault's start places the same defense again,
//! and a battle to its end is deterministic. Shipped content, maps and missions; only the
//! public API.

use sim::core::ids::DestructibleId;
use sim::forces::Side;
use sim::objectives::{Outcome, WinReason};
use sim::orders::due;
use sim::setup::Defense;
use sim::{
    Command, ContentDef, MapDef, MissionSetup, Order, PresentationEvent, ScheduledCommand, Sim,
    Start,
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

fn hold_the_line() -> MissionSetup {
    serde_json::from_str(include_str!("../../../content/missions/river-town.json")).unwrap()
}

fn demolish() -> MissionSetup {
    serde_json::from_str(include_str!(
        "../../../content/missions/river-town-bridges.json"
    ))
    .unwrap()
}

fn hold_log() -> Vec<ScheduledCommand> {
    serde_json::from_str(include_str!(
        "../../../content/missions/river-town.defense.json"
    ))
    .unwrap()
}

fn demolish_log() -> Vec<ScheduledCommand> {
    serde_json::from_str(include_str!(
        "../../../content/missions/river-town-bridges.defense.json"
    ))
    .unwrap()
}

/// The bridges the player has wired and that still stand: blow them.
fn blow_wired(sim: &Sim) -> Vec<Command> {
    let rules = sim.content().combat().wire;
    (0..3)
        .map(DestructibleId)
        .filter(|&b| {
            sim.charges().wired(Side::Defender, b, &rules)
                && sim.map().destructible(b).state != sim::map::DestructibleState::Destroyed
        })
        .map(|bridge| Command::new(Order::Blow { bridge }))
        .collect()
}

/// Plays `log` (and, if `blow`, blows each bridge once wired) until the battle is decided
/// or `seconds` pass. Returns the defense reported at the assault's start.
fn play(sim: &mut Sim, log: &[ScheduledCommand], blow: bool, seconds: u32) -> Option<Defense> {
    let mut defense = None;
    for _ in 0..seconds * TICKS_PER_SECOND {
        let mut commands = due(log, sim.tick().0);
        if blow {
            commands.extend(blow_wired(sim));
        }
        let out = sim.step(&commands);
        for e in out.events {
            if let PresentationEvent::Defense { defense: d } = e {
                defense = Some(d);
            }
        }
        if sim.phase().resolved() {
            break;
        }
    }
    defense
}

/// Plays seeds 1–10, each on its own thread (each battle is its own single-threaded `Sim`),
/// and returns each seed with what `battle` gave, in seed order.
fn each_seed<T: Send>(battle: impl Fn(u64) -> T + Sync) -> Vec<(u64, T)> {
    std::thread::scope(|scope| {
        let battle = &battle;
        let handles: Vec<_> = (1..=10)
            .map(|seed| scope.spawn(move || (seed, battle(seed))))
            .collect();
        handles
            .into_iter()
            .map(|h| {
                h.join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    })
}

#[test]
fn hold_the_line_resolves_in_every_seed() {
    let results = each_seed(|seed| {
        let mut sim = Sim::new(&content(), &map(), &hold_the_line(), seed).unwrap();
        play(&mut sim, &hold_log(), false, 30 + 600 + 5);
        sim.result()
    });
    for (seed, result) in results {
        assert!(result.is_some(), "seed {seed}: unresolved");
        let result = result.unwrap();
        assert!(result.held <= 600.0, "seed {seed}: {}", result.held);
    }
}

#[test]
fn delay_and_demolish_can_be_won() {
    let mut wins = 0;
    let results = each_seed(|seed| {
        let mut sim = Sim::new(&content(), &map(), &demolish(), seed).unwrap();
        play(&mut sim, &demolish_log(), true, 30 + 600 + 5);
        sim.result()
    });
    for (seed, result) in results {
        let result = result.unwrap_or_else(|| panic!("seed {seed}: unresolved"));
        if result.outcome
            == (Outcome::Won {
                reason: WinReason::BridgesDown,
            })
        {
            wins += 1;
            assert!(result.card.is_some());
        }
    }
    assert!(wins >= 1, "won {wins} of 10");
}

#[test]
fn the_reported_defense_places_the_same_defense_again() {
    for (mission, log) in [(hold_the_line(), hold_log()), (demolish(), demolish_log())] {
        let mut sim = Sim::new(&content(), &map(), &mission, 7).unwrap();
        let reported = play(&mut sim, &log, false, 31).expect("the assault started");
        let mut retry = mission.clone();
        let Start::Prep(prep) = &mut retry.start else {
            panic!("a prep mission");
        };
        prep.defense = reported.clone();
        let mut again = Sim::new(&content(), &map(), &retry, 7).unwrap();
        assert_eq!(again.defense(), reported);
        let out = again.step(&[Command::new(Order::StartAssault)]);
        let reported_again = out.events.into_iter().find_map(|e| match e {
            PresentationEvent::Defense { defense } => Some(defense),
            _ => None,
        });
        assert_eq!(reported_again, Some(reported));
    }
}

#[test]
fn a_battle_to_its_end_is_deterministic() {
    let run = || {
        let mut sim = Sim::new(&content(), &map(), &demolish(), 3).unwrap();
        let mut hashes = Vec::new();
        for _ in 0..(30 + 600 + 5) * TICKS_PER_SECOND {
            let mut commands = due(&demolish_log(), sim.tick().0);
            commands.extend(blow_wired(&sim));
            sim.step(&commands);
            hashes.push(sim.state_hash());
            if sim.phase().resolved() {
                break;
            }
        }
        (hashes, sim.result())
    };
    let (a, ra) = run();
    let (b, rb) = run();
    assert_eq!(a, b);
    assert_eq!(ra, rb);
}

#[test]
fn every_shipped_mission_starts() {
    for json in [
        include_str!("../../../content/missions/river-town.json"),
        include_str!("../../../content/missions/river-town-bridges.json"),
        include_str!("../../../content/debug/river-hold.json"),
        include_str!("../../../content/debug/river-hold-quiet.json"),
        include_str!("../../../content/debug/river-wire.json"),
    ] {
        let setup: MissionSetup = serde_json::from_str(json).unwrap();
        let sim = Sim::new(&content(), &map(), &setup, 1).unwrap_or_else(|e| panic!("{e}"));
        assert!(sim.mission().objective.is_some());
    }
}
