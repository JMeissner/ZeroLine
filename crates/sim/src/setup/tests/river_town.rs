//! The shipped River town missions on the River town map: what they contain and that
//! they validate. Run with `npm run test:river`; `test:fast` skips them.

use super::*;
use crate::testing::river_crossing;

#[test]
fn the_demo_scenario_parses_and_is_valid() {
    let setup = river_crossing();
    let content = shipped_content();
    let agents: u32 = setup
        .squads()
        .iter()
        .map(|g| g.count * content.unit(content.unit_id(&g.unit).unwrap()).squad_size)
        .sum();
    assert_eq!(agents, 3000);
    let map = Map::load(&crate::testing::river_town()).unwrap();
    let (mission, groups) = setup.validate(&content, &map).unwrap();
    assert_eq!(groups.len(), setup.squads().len());
    assert_eq!(
        mission.opens,
        Phase::Assault {
            since: crate::core::clock::Tick(0)
        }
    );
    assert_eq!(mission.budget, 0);
}

#[test]
fn the_shipped_mission_parses_and_is_valid() {
    let setup: MissionSetup = serde_json::from_str(include_str!(
        "../../../../../content/missions/river-town.json"
    ))
    .unwrap();
    let map = Map::load(&crate::testing::river_town()).unwrap();
    let (mission, groups) = setup.validate(&shipped_content(), &map).unwrap();
    assert_eq!(groups, []);
    assert_eq!(mission.opens, Phase::Prep);
    assert_eq!(mission.budget, 2330);
    assert_eq!(mission.deploy_sectors.len(), 5);
    assert_eq!(mission.units.len(), 7);
    assert_eq!(mission.structures.len(), 8);
    assert_eq!(mission.waves.len(), 4);
    assert_eq!(mission.interval.0, 90 * 20);
    assert_eq!(mission.starting.defender.len(), 5);
    assert_eq!(mission.starting.attacker.len(), 3);
    // The first wave: M6's attack, at 70% (it arrives from the entries, concentrated).
    let content = shipped_content();
    let first: u32 = mission.waves[0]
        .groups
        .iter()
        .map(|g| g.count * content.unit(g.unit).squad_size)
        .sum();
    assert_eq!(first, 294);
    // West of the river, not east of it.
    assert!(
        *mission
            .deploy
            .get(crate::core::grid::Cell { x: 100, y: 100 })
    );
    assert!(
        !mission
            .deploy
            .get(crate::core::grid::Cell { x: 260, y: 100 })
    );
}

#[test]
fn the_shipped_missions_validate() {
    let content = shipped_content();
    let map = Map::load(&crate::testing::river_town()).unwrap();
    for json in [
        include_str!("../../../../../content/missions/river-town.json"),
        include_str!("../../../../../content/debug/river-breach.json"),
        include_str!("../../../../../content/debug/river-battle.json"),
        include_str!("../../../../../content/debug/river-crossing.json"),
    ] {
        let setup: MissionSetup = serde_json::from_str(json).unwrap();
        setup.validate(&content, &map).unwrap();
    }
}

#[test]
fn the_shipped_missions_validate_and_only_river_town_has_abilities() {
    let content = shipped_content();
    let map = Map::load(&crate::testing::river_town()).unwrap();
    let town: MissionSetup = serde_json::from_str(include_str!(
        "../../../../../content/missions/river-town.json"
    ))
    .unwrap();
    let (mission, _) = town.validate(&content, &map).unwrap();
    let names = |side: Side| -> Vec<String> {
        mission
            .abilities
            .of(side)
            .uses
            .iter()
            .map(|&a| content.ability(a).id.clone())
            .collect()
    };
    assert_eq!(
        names(Side::Defender),
        ["artillery_barrage", "recon_drone", "air_strike"]
    );
    assert_eq!(names(Side::Attacker), ["artillery_barrage"]);
    // Its abilities are paid for by the buildings that cast them, not in command points.
    for side in Side::BOTH {
        assert_eq!(mission.abilities.of(side).points.max, 0);
    }
    let (debug, _) = river_crossing().validate(&content, &map).unwrap();
    for side in Side::BOTH {
        assert_eq!(debug.abilities.of(side).uses, []);
        assert_eq!(debug.abilities.of(side).points.max, 0);
    }
}
