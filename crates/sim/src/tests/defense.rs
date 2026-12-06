//! A defense in the setup (plan M10, Step 2): placed before the first tick through the
//! order checks, paid for, sold back like anything bought, and reported in the same format
//! when the assault starts.

use crate::core::grid::Cell;
use crate::core::ids::DestructibleId;
use crate::core::math::vec2;
use crate::forces::{PerSide, Side, SquadOrder, SquadRef};
use crate::map::MapDef;
use crate::orders::{Command, Order};
use crate::output::PresentationEvent;
use crate::setup::{
    Defense, DefensePlace, DefenseSquad, DefenseStructure, DefenseZone, MissionSetup, Prep,
    SetupError, Start,
};
use crate::testing::{TestMap, rect, shipped_content_def};
use crate::{Sim, View};

/// 120 × 40 m: sector W west of a river (x = 56–64 m) with one bridge (y = 18–22 m) and a
/// house; sector E east of it.
fn map() -> MapDef {
    let row = format!("{}~~~~{}", ".".repeat(28), ".".repeat(28));
    let rows: Vec<&str> = vec![row.as_str(); 20];
    let sectors = format!("{}{}", "W".repeat(30), "E".repeat(30));
    TestMap::rows(&rows)
        .sectors(&vec![sectors.as_str(); 20])
        .bridge("Bridge", rect(27, 9, 6, 2))
        .building("House", rect(5, 3, 2, 2), 4)
        .entry("East", vec2(118.0, 20.0))
        .build()
}

fn defense() -> Defense {
    let squad = |unit: &str, to| DefenseSquad {
        unit: unit.into(),
        to,
    };
    Defense {
        zones: vec![DefenseZone {
            area: rect(10, 5, 2, 8),
        }],
        squads: vec![
            squad("rifle_squad", DefensePlace::Zone { zone: 0 }),
            squad(
                "mg_team",
                DefensePlace::Building {
                    building: "House".into(),
                },
            ),
            squad(
                "rifle_squad",
                DefensePlace::Point {
                    at: vec2(30.0, 30.0),
                },
            ),
            squad(
                "engineers",
                DefensePlace::Wire {
                    bridge: "Bridge".into(),
                },
            ),
        ],
        structures: vec![DefenseStructure {
            structure: "sandbags".into(),
            at: Cell { x: 14, y: 6 },
            turned: true,
            length: None,
        }],
    }
}

fn setup(defense: Defense) -> MissionSetup {
    MissionSetup {
        start: Start::Prep(Prep {
            budget: 1000,
            deploy: vec!["Sector W".into()],
            units: vec!["rifle_squad".into(), "mg_team".into(), "engineers".into()],
            structures: vec!["sandbags".into()],
            defense,
        }),
        ..MissionSetup::assault(
            Vec::new(),
            PerSide {
                defender: vec2(2.0, 20.0),
                attacker: vec2(118.0, 20.0),
            },
            PerSide {
                defender: vec!["Sector W".into()],
                attacker: vec!["Sector E".into()],
            },
        )
    }
}

fn sim(defense: Defense) -> Result<Sim, SetupError> {
    Sim::new(&shipped_content_def(), &map(), &setup(defense), 1)
}

#[test]
fn the_defense_is_placed_and_paid_for_before_the_first_tick() {
    let sim = sim(defense()).unwrap();
    // 85 + 120 + 85 + 90 for the squads, 20 for the sandbags.
    assert_eq!(sim.budget(), 1000 - 400);
    assert_eq!(sim.zones().len(), 1);
    assert_eq!(sim.map().structures().iter().count(), 1);
    let orders: Vec<SquadOrder> = sim.forces().squads.iter().map(|(_, s)| s.order).collect();
    assert!(matches!(orders[0], SquadOrder::HoldZone { .. }));
    assert_eq!(
        orders[1],
        SquadOrder::Garrison {
            building: DestructibleId(1)
        }
    );
    assert_eq!(
        orders[2],
        SquadOrder::MoveTo {
            to: vec2(30.0, 30.0)
        }
    );
    assert_eq!(
        orders[3],
        SquadOrder::Wire {
            bridge: DestructibleId(0)
        }
    );
    assert_eq!(sim.agent_count(), 10 + 4 + 10 + 6);
    // It's what the sim reports as standing.
    assert_eq!(sim.defense(), defense());
}

#[test]
fn a_defense_that_couldnt_be_bought_names_the_entry() {
    let mut over = defense();
    over.squads = vec![
        DefenseSquad {
            unit: "mg_team".into(),
            to: DefensePlace::Zone { zone: 0 },
        };
        9
    ];
    let error = |d| sim(d).unwrap_err().to_string();
    assert_eq!(
        error(over),
        "setup.start.defense.squads[8]: Not enough budget: needs 120, 40 left"
    );
    let mut outside = defense();
    outside.squads[2].to = DefensePlace::Point {
        at: vec2(100.0, 20.0),
    };
    assert_eq!(
        error(outside),
        "setup.start.defense.squads[2]: Outside your deployment area"
    );
    let mut wet = defense();
    wet.structures[0].at = Cell { x: 28, y: 2 };
    assert_eq!(
        error(wet),
        "setup.start.defense.structures[0]: Sandbag position can't go on water"
    );
    let mut wet = defense();
    wet.squads[2].to = DefensePlace::Point {
        at: vec2(57.0, 2.0),
    };
    assert_eq!(
        error(wet),
        "setup.start.defense.squads[2]: Rifle squad can't go there: water"
    );
    let mut zone = defense();
    zone.squads[0].to = DefensePlace::Zone { zone: 3 };
    assert_eq!(
        error(zone),
        "setup.start.defense.squads[0]: the defense has no zone 3"
    );
    let mut wiring = defense();
    wiring.squads[3].unit = "rifle_squad".into();
    assert_eq!(
        error(wiring),
        "setup.start.defense.squads[3]: Engineers can wire bridges, Rifle squad can't"
    );
}

#[test]
fn everything_placed_sells_back_in_prep() {
    let mut sim = sim(defense()).unwrap();
    let squads: Vec<SquadRef> = sim
        .forces()
        .squads
        .iter()
        .map(|(id, _)| SquadRef::of(id))
        .collect();
    let structure = sim.map().structures().iter().next().unwrap().0;
    let mut sell: Vec<Command> = squads
        .into_iter()
        .map(|squad| Command::new(Order::Withdraw { squad }))
        .collect();
    sell.push(Command::new(Order::RemoveStructure {
        structure: crate::map::StructureRef::of(structure),
    }));
    let out = sim.step(&sell);
    assert!(
        !out.events
            .iter()
            .any(|e| matches!(e, PresentationEvent::CommandRejected { .. })),
        "{:?}",
        out.events
    );
    assert_eq!(sim.budget(), 1000);
}

#[test]
fn engineers_walk_to_the_bridge_in_prep_and_wire_only_in_the_assault() {
    let mut sim = sim(defense()).unwrap();
    for _ in 0..600 {
        sim.step(&[]);
    }
    assert_eq!(sim.charges().work(Side::Defender, DestructibleId(0)).0, 0);
    let engineers = sim.forces().squads.iter().nth(3).unwrap().0;
    let near = sim
        .forces()
        .agents
        .of_squad(engineers)
        .filter(|(_, a)| sim.map().distance_to(DestructibleId(0), a.pos) <= 10.0)
        .count();
    assert_eq!(near, 6);
    let out = sim.step(&[Command::new(Order::StartAssault)]);
    let reported = out.events.iter().find_map(|e| match e {
        PresentationEvent::Defense { defense } => Some(defense.clone()),
        _ => None,
    });
    assert_eq!(reported, Some(defense()));
    assert_eq!(
        out.events_for(View::of(Side::Attacker))
            .events
            .iter()
            .filter(|e| matches!(e, PresentationEvent::Defense { .. }))
            .count(),
        0
    );
    sim.step(&[]);
    assert!(sim.charges().work(Side::Defender, DestructibleId(0)).0 > 0);
}

#[test]
fn a_reported_defense_places_the_same_defense_again() {
    let mut sim = sim(defense()).unwrap();
    // Change the defense in prep: one more squad into the zone, then start.
    let zone = crate::zones::ZoneRef::of(sim.zones().iter().next().unwrap().0);
    let rifles = sim.content().unit_id("rifle_squad").unwrap();
    sim.step(&[Command::new(Order::Deploy {
        unit: rifles,
        to: crate::orders::Place::Zone { zone },
    })]);
    let out = sim.step(&[Command::new(Order::StartAssault)]);
    let reported = out
        .events
        .iter()
        .find_map(|e| match e {
            PresentationEvent::Defense { defense } => Some(defense.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(reported.squads.len(), 5);
    let retry =
        super::Sim::new(&shipped_content_def(), &map(), &setup(reported.clone()), 1).unwrap();
    assert_eq!(retry.defense(), reported);
    assert_eq!(retry.budget(), sim.budget());
}
