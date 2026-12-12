//! M18's done criterion on River town, in code: the defender's AA shoots down the enemy's
//! air strikes, and without AA nothing does (`content/debug/river-town-air.json`, with its
//! defense: River town's example defense plus an AA team, a Flak tank, a SAM carrier and an
//! AA gun). Shipped content and map; only the public API.

use sim::setup::{Defense, Start};
use sim::{Command, ContentDef, MapDef, MissionSetup, Order, PresentationEvent, Sim};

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

fn river_town() -> MapDef {
    serde_json::from_str(include_str!("../../../content/maps/river-town.json")).unwrap()
}

/// The air mission with its defense placed; without the AA in it when `aa` is false.
fn setup(aa: bool) -> MissionSetup {
    let mut setup: MissionSetup =
        serde_json::from_str(include_str!("../../../content/debug/river-town-air.json")).unwrap();
    let mut defense: Defense = serde_json::from_str(include_str!(
        "../../../content/debug/river-town-air.defense.json"
    ))
    .unwrap();
    if !aa {
        let aa_units = [
            "aa_team",
            "flak_tank",
            "sam_carrier",
            "aa_gun",
            "sam_battery",
        ];
        defense
            .squads
            .retain(|s| !aa_units.contains(&s.unit.as_str()));
    }
    let Start::Prep(prep) = &mut setup.start else {
        panic!("a prep mission");
    };
    prep.defense = defense;
    setup
}

/// The enemy's sorties and how many of them were shot down in the first `seconds` of the
/// assault.
fn downed(aa: bool, seed: u64, seconds: u32) -> (u32, u32) {
    let mut sim = Sim::new(&content(), &river_town(), &setup(aa), seed).unwrap();
    sim.step(&[Command::new(Order::StartAssault)]);
    let (mut called, mut down) = (0, 0);
    for _ in 0..seconds * TICKS_PER_SECOND {
        for e in &sim.step(&[]).events {
            match e {
                PresentationEvent::StrikeCalled { side, ability, .. }
                    if *side == sim::forces::Side::Attacker
                        && sim.catalog().abilities[usize::from(*ability)]
                            .carrier
                            .is_some() =>
                {
                    called += 1;
                }
                PresentationEvent::AircraftDowned { side, .. }
                    if *side == sim::forces::Side::Attacker =>
                {
                    down += 1;
                }
                _ => {}
            }
        }
    }
    (called, down)
}

#[test]
fn the_defenders_aa_downs_enemy_aircraft_and_nothing_else_does() {
    for seed in 1..=2 {
        let (called, down) = downed(true, seed, 240);
        assert!(called >= 2, "seed {seed}: {called} sorties");
        assert!(down >= 1, "seed {seed}: none of {called} sorties shot down");
        let (called, down) = downed(false, seed, 240);
        assert!(called >= 1, "seed {seed}: {called} sorties");
        assert_eq!(down, 0, "seed {seed}: shot down without AA");
    }
}
