//! M6's done criterion on River town, in code: the shipped mission opens in prep, the
//! shipped defense (`content/missions/river-town.defense.json`, a command log) buys a full
//! defense within the budget, the defense stands before the assault, and the assault
//! reaches the bridge its first push names (M8: one axis at a time). Invalid placements are rejected with a reason. Shipped content,
//! map and mission; only the public API.

use sim::behavior::SquadStatus;
use sim::core::grid::Cell;
use sim::core::ids::{StructureDefId, UnitDefId};
use sim::core::math::{Vec2, vec2};
use sim::forces::Side;
use sim::map::CellArea;
use sim::orders::{Layout, due};
use sim::{
    Command, ContentDef, MapDef, MissionSetup, Order, Phase, Place, PresentationEvent,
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

fn defense() -> Vec<ScheduledCommand> {
    serde_json::from_str(include_str!(
        "../../../content/missions/river-town.defense.json"
    ))
    .unwrap()
}

fn sim(seed: u64) -> Sim {
    Sim::new(&content(), &map(), &mission(), seed).unwrap()
}

/// Steps `ticks` ticks of the defense log; returns every event.
fn play(sim: &mut Sim, log: &[ScheduledCommand], ticks: u32) -> Vec<PresentationEvent> {
    let mut events = Vec::new();
    for _ in 0..ticks {
        let out = sim.step(&due(log, sim.tick().0));
        events.extend(out.events);
    }
    events
}

fn rejections(events: &[PresentationEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            PresentationEvent::CommandRejected { reason, .. } => Some(reason.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_full_defense_fits_the_budget_and_stands_before_the_assault() {
    let mut s = sim(SEED);
    assert_eq!(s.phase(), Phase::Prep);
    assert_eq!(s.budget(), 2330);
    assert_eq!(s.agent_count(), 0);
    let log = defense();
    let events = play(&mut s, &log, START);
    assert_eq!(rejections(&events), [] as [String; 0]);
    assert_eq!(s.phase(), Phase::Prep);
    let left = s.budget();
    assert!(
        left <= 100,
        "{left} left: the defense should spend most of it"
    );

    let snapshot = s.snapshot(View::of(Side::Defender));
    assert_eq!(snapshot.supplies(), left);
    assert_eq!(snapshot.zones().count(), 6);
    assert!(snapshot.zones().all(|z| z.squads == 2));
    let structures: Vec<_> = snapshot.structures().collect();
    // The lines, the roadblock and the minefield, the gun, drone station and air control
    // post, and the mission's command post (the enemy's gun is in the fog).
    assert_eq!(structures.len(), 19);
    // The roadblock stands on Town bridge, the minefield before the ford.
    assert!(structures.iter().any(|st| st.def == 1
        && st.area
            == CellArea {
                x: 200,
                y: 98,
                width: 1,
                height: 5
            }));
    assert!(structures.iter().any(|st| st.def == 2 && st.charges == 8));

    // Every bought squad holds its zone or sits in its building.
    let squads: Vec<_> = snapshot.squads().collect();
    assert_eq!(squads.len(), 16);
    for sq in &squads {
        assert!(
            matches!(sq.status, SquadStatus::Holding | SquadStatus::Garrisoned),
            "{sq:?}"
        );
    }
    let garrisoned = squads
        .iter()
        .filter(|sq| sq.status == SquadStatus::Garrisoned)
        .count();
    assert_eq!(garrisoned, 4);
    // The attacker sees none of it, and certainly not the minefield.
    let theirs = s.snapshot(View::of(Side::Attacker));
    assert_eq!(theirs.zones().count(), 0);
    assert!(theirs.structures().all(|st| st.def != 2));
}

#[test]
#[allow(clippy::cast_precision_loss)] // cell coordinates of a few hundred
fn the_assault_starts_and_reaches_the_bridge_it_masses_on() {
    let mut s = sim(SEED);
    let log = defense();
    play(&mut s, &log, START);
    let defenders = s.agent_count();
    let events = play(&mut s, &log, 1);
    assert!(events.contains(&PresentationEvent::AssaultStarted));
    assert_eq!(
        s.phase(),
        Phase::Assault {
            since: sim::Tick(START)
        }
    );
    // The first wave of the attack (the rest come later).
    assert!(s.agent_count() > defenders + 250);

    // Contact at a bridge: a shot fired from or at a point within 60 m of it.
    let bridges: Vec<Vec2> = ["North bridge", "Town bridge", "Mill bridge"]
        .iter()
        .map(|name| {
            let d = s
                .map()
                .destructibles()
                .iter()
                .find(|d| d.name == *name)
                .unwrap();
            vec2(
                (d.area.min.x + d.area.max.x + 1) as f32,
                (d.area.min.y + d.area.max.y + 1) as f32,
            )
        })
        .collect();
    // The west-bank sector each bridge leads into.
    let sector = |name: &str| {
        s.map()
            .sectors
            .iter()
            .find(|(_, sec)| sec.name == name)
            .unwrap()
            .0
    };
    let leads = [
        sector("North crossing"),
        sector("Old town"),
        sector("Mill quarter"),
    ];
    let mut target = None;
    let mut contact = [false; 3];
    for _ in 0..300 * TICKS_PER_SECOND {
        for e in s.step(&[]).events {
            match e {
                PresentationEvent::Intel {
                    report: sim::ai::Report::Massing { sector, .. },
                } => {
                    target.get_or_insert(sector);
                }
                PresentationEvent::Shot { from, to, .. } => {
                    for (i, b) in bridges.iter().enumerate() {
                        contact[i] |= (from - *b).length() < 60.0 || (to - *b).length() < 60.0;
                    }
                }
                _ => {}
            }
        }
        if let Some(t) = target
            && let Some(i) = leads.iter().position(|&l| l == t)
            && contact[i]
        {
            break;
        }
    }
    let target = target.expect("a first push");
    let i = leads.iter().position(|&l| l == target).expect("a crossing");
    assert!(contact[i], "no contact at {:?}", bridges[i]);
}

#[test]
fn invalid_placements_are_rejected_with_a_reason() {
    let mut s = sim(SEED);
    let log = defense();
    play(&mut s, &log, 1);
    let rifles = UnitDefId(0);
    let zone = |x, y| Place::NewZone {
        area: CellArea {
            x,
            y,
            width: 4,
            height: 2,
        },
    };
    // Sandbags (0) and a roadblock (1) at their default length, along x.
    let build = |structure: u16, x, y| {
        let length = [4, 5][usize::from(structure)];
        Command::new(Order::Build {
            structure: StructureDefId(structure),
            layout: Layout::Line {
                from: Cell { x, y },
                to: Cell {
                    x: x + length - 1,
                    y,
                },
            },
        })
    };
    let out = s.step(&[
        // Across the river, in the East suburb.
        Command::new(Order::Deploy {
            unit: rifles,
            to: zone(250, 100),
        }),
        // Sandbags in the river, on the Mill quarter's side.
        build(0, 196, 120),
        // A roadblock on the Town hall.
        build(1, 160, 90),
        // More than the 65 left.
        Command::new(Order::Deploy {
            unit: rifles,
            to: zone(120, 60),
        }),
    ]);
    assert_eq!(
        rejections(&out.events),
        [
            "Outside your deployment area",
            "Sandbag position can't go on water",
            "Overlaps Town hall",
            "Not enough budget: needs 85, 65 left",
        ]
    );
    play(&mut s, &log, START);
    let out = s.step(&[build(0, 120, 60)]);
    assert_eq!(rejections(&out.events), ["The assault has started"]);
}

#[test]
fn prep_and_the_assault_are_deterministic() {
    let log = defense();
    let ticks = 2400;
    let run = |seed| {
        let mut s = sim(seed);
        (0..ticks)
            .map(|_| {
                s.step(&due(&log, s.tick().0));
                s.state_hash()
            })
            .collect::<Vec<u64>>()
    };
    let a = run(SEED);
    assert_eq!(a, run(SEED));
    let b = run(SEED + 1);
    let by = (START + 200) as usize;
    assert_ne!(a[by], b[by]);
}
