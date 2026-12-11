//! M4's and M5's done criteria on River town, in code: two forces fight across the river;
//! garrisons and morale change the battle, and a broken attack streams back east; the
//! results are deterministic, and forest and buildings block sight. Shipped content and
//! map; only the public API.

use sim::behavior::SquadStatus;
use sim::core::ids::DestructibleId;
use sim::core::math::{Vec2, vec2};
use sim::forces::{PerSide, Side, SquadOrder, SquadRef};
use sim::map::GroundKind;
use sim::setup::SquadGroup;
use sim::vision::line_clear;
use sim::{Command, ContentDef, MapDef, MissionSetup, Order, PresentationEvent, Sim, View};

const TICKS_PER_SECOND: u32 = 20;

/// River town's sectors: the west bank the defender's, the east bank the attacker's.
fn territory() -> PerSide<Vec<String>> {
    let names = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect();
    PerSide {
        defender: names(&[
            "West road",
            "North crossing",
            "Old town",
            "Church hill",
            "Mill quarter",
        ]),
        attacker: names(&["East fields", "East suburb", "South woods"]),
    }
}
/// On the main road, behind each side's lines (as in the debug setups).
const HOME: PerSide<Vec2> = PerSide {
    defender: Vec2 { x: 150.0, y: 201.0 },
    attacker: Vec2 { x: 600.0, y: 201.0 },
};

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

fn river_battle() -> MissionSetup {
    serde_json::from_str(include_str!("../../../content/debug/river-battle.json")).unwrap()
}

fn sim(setup: &MissionSetup, seed: u64) -> Sim {
    Sim::new(&content(), &river_town(), setup, seed).unwrap()
}

fn alive(sim: &Sim, side: Side) -> usize {
    sim.snapshot(View::All)
        .agents()
        .filter(|a| a.side == side as u8)
        .count()
}

fn holding(unit: &str, side: Side, at: Vec2) -> SquadGroup {
    SquadGroup {
        unit: unit.into(),
        side,
        at,
        count: 1,
        order: SquadOrder::Hold,
    }
}

/// Every event of `seconds` of battle, with the sim after it.
fn run(sim: &mut Sim, seconds: u32, mut each: impl FnMut(&Sim, &[PresentationEvent])) {
    for _ in 0..seconds * TICKS_PER_SECOND {
        let out = sim.step(&[]);
        each(sim, &out.events);
    }
}

#[test]
fn both_sides_fire_and_lose_soldiers_within_a_minute() {
    let setup = river_battle();
    for seed in 1..=2 {
        let mut s = sim(&setup, seed);
        let start = [alive(&s, Side::Defender), alive(&s, Side::Attacker)];
        let mut fired = [false; 2];
        run(&mut s, 60, |_, events| {
            for e in events {
                if let PresentationEvent::Shot { side, .. } = e {
                    fired[*side as usize] = true;
                }
            }
        });
        assert_eq!(fired, [true, true], "seed {seed}");
        let after = [alive(&s, Side::Defender), alive(&s, Side::Attacker)];
        assert!(after[0] < start[0] && after[1] < start[1], "seed {seed}");
    }
}

/// How one battle went: who still stands, losses, and for each attacking squad routed at
/// the end how far east it got from where it broke.
#[derive(Debug, Default)]
struct Report {
    /// Per side: whether it has a squad that isn't routed.
    standing: [bool; 2],
    lost: [usize; 2],
    /// Attacking squads alive when the battle is decided, and those routed or falling back.
    attackers_left: usize,
    attackers_shaken: usize,
    /// For each attacking squad routed at the end of the aftermath: meters east of where it
    /// last broke.
    fled: Vec<f32>,
}

impl Report {
    fn defender_won(&self) -> bool {
        self.standing == [true, false]
    }
}

/// How long a battle runs on after it's decided, s.
const AFTERMATH: u32 = 25;

/// Runs `setup` until one side has no squad standing (Decision 15) or 300 s pass, then
/// `AFTERMATH` more seconds.
fn battle(setup: &MissionSetup, seed: u64) -> Report {
    let mut s = sim(setup, seed);
    let start = [alive(&s, Side::Defender), alive(&s, Side::Attacker)];
    let mut broke_at: std::collections::BTreeMap<SquadRef, Vec2> =
        std::collections::BTreeMap::new();
    let mut report = Report::default();
    for _ in 0..300 * TICKS_PER_SECOND {
        for e in s.step(&[]).events {
            if let PresentationEvent::SquadBroke { squad, at, .. } = e {
                broke_at.insert(squad, at);
            }
        }
        report.standing = Side::BOTH.map(|side| {
            s.forces()
                .squads
                .iter()
                .any(|(_, q)| q.side == side && !q.state.routed())
        });
        if report.standing.contains(&false) {
            break;
        }
    }
    let decided = s.snapshot(View::All);
    for record in decided.squads().filter(|r| r.side == Side::Attacker as u8) {
        report.attackers_left += 1;
        if matches!(
            record.status,
            SquadStatus::Routed | SquadStatus::FallingBack
        ) {
            report.attackers_shaken += 1;
        }
    }
    // Watch the beaten side run for a while.
    for _ in 0..AFTERMATH * TICKS_PER_SECOND {
        for e in s.step(&[]).events {
            if let PresentationEvent::SquadBroke { squad, at, .. } = e {
                broke_at.insert(squad, at);
            }
        }
    }
    report.lost = [
        start[0] - alive(&s, Side::Defender),
        start[1] - alive(&s, Side::Attacker),
    ];
    let snapshot = s.snapshot(View::All);
    for record in snapshot.squads().filter(|r| r.side == Side::Attacker as u8) {
        if record.status == SquadStatus::Routed
            && let Some(at) = broke_at.get(&record.squad)
        {
            report.fled.push(record.centroid.x - at.x);
        }
    }
    report
}

/// `battle` over `seeds`, on as many threads as there are cores.
fn battles(setup: &MissionSetup, seeds: std::ops::RangeInclusive<u64>) -> Vec<Report> {
    let seeds: Vec<u64> = seeds.collect();
    let threads = std::thread::available_parallelism().map_or(4, std::num::NonZero::get);
    let chunk = seeds.len().div_ceil(threads);
    std::thread::scope(|scope| {
        let handles: Vec<_> = seeds
            .chunks(chunk)
            .map(|part| {
                scope.spawn(move || {
                    part.iter()
                        .map(|&seed| battle(setup, seed))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("a battle panicked"))
            .collect()
    })
}

/// The same soldiers, holding where they stand instead of going into the buildings.
fn in_the_open(setup: &MissionSetup) -> MissionSetup {
    let mut open = setup.clone();
    let sim::Start::Assault { squads } = &mut open.start else {
        unreachable!("a battle")
    };
    for group in squads {
        if matches!(group.order, SquadOrder::Garrison { .. }) {
            group.order = SquadOrder::Hold;
        }
    }
    open
}

#[test]
fn walls_and_morale_change_the_battle_and_the_line_collapses_visibly() {
    let setup = river_battle();
    let garrisoned = battles(&setup, 1..=20);
    let open = battles(&in_the_open(&setup), 1..=20);
    let wins = |r: &[Report]| r.iter().filter(|b| b.defender_won()).count();
    assert!(
        wins(&garrisoned) > wins(&open),
        "garrisoned {} vs open {}",
        wins(&garrisoned),
        wins(&open)
    );
    let lost = |side: usize| garrisoned.iter().map(|b| b.lost[side]).sum::<usize>();
    #[allow(clippy::cast_precision_loss)]
    let ratio = lost(1) as f32 / lost(0).max(1) as f32;
    assert!(ratio >= 1.5, "attackers lost {} to {}", lost(1), lost(0));

    // Where the defenders win, the attack has broken: most of what's left still runs or
    // falls back after the aftermath, and the runners are well on their way east.
    for b in garrisoned.iter().filter(|b| b.defender_won()) {
        assert!(2 * b.attackers_shaken >= b.attackers_left, "{b:?}");
        if !b.fled.is_empty() {
            #[allow(clippy::cast_precision_loss)]
            let mean = b.fled.iter().sum::<f32>() / b.fled.len() as f32;
            assert!(mean >= 50.0, "{b:?}");
        }
    }
}

#[test]
fn garrisons_keep_to_their_buildings() {
    use sim::behavior::Stance;
    let mut s = sim(&river_battle(), 3);
    let mut seated_seen = 0;
    run(&mut s, 120, |sim, _| {
        for (id, a) in sim.forces().agents.iter() {
            let Stance::Seated { building, .. } = sim.stances().get(id) else {
                continue;
            };
            seated_seen += 1;
            let area = sim.map().destructible(building).area;
            let cell = sim.map().cell_at(a.pos).unwrap();
            let inside = (area.min.x..=area.max.x).contains(&cell.x)
                && (area.min.y..=area.max.y).contains(&cell.y);
            // A soldier who just took his seat is still at the door.
            assert!(
                inside || sim::map::seats::next_to(area, cell),
                "{id:?} at {:?}, seated in {building:?}",
                a.pos
            );
        }
    });
    assert!(seated_seen > 0, "nobody garrisoned");
}

#[test]
fn every_shot_is_in_range_and_in_a_clear_line() {
    let mut s = sim(&river_battle(), 3);
    let ranges: Vec<f32> = s.content().weapons().map(|(_, w)| w.range).collect();
    let hill = s.content().combat().hill.range;
    let mut shots = 0;
    run(&mut s, 90, |sim, events| {
        for e in events {
            if let PresentationEvent::Shot {
                from, to, weapon, ..
            } = *e
            {
                shots += 1;
                let range = ranges[usize::from(weapon)] * hill;
                assert!((to - from).length() <= range + 1e-3, "{from:?} → {to:?}");
                let sight = &sim.content().combat().sight;
                assert!(line_clear(sim.map().ground(), sight, from, to));
            }
        }
    });
    assert!(shots > 100, "{shots}");
}

#[test]
fn the_forest_hides_a_squad_deep_in_it() {
    // A defender on the west bank; an attacker 46 m deep in the South woods, 100 m away.
    let setup = MissionSetup::assault(
        vec![
            holding("rifle_squad", Side::Defender, vec2(370.0, 320.0)),
            holding("rifle_squad", Side::Attacker, vec2(470.0, 320.0)),
        ],
        HOME,
        territory(),
    );
    let mut s = sim(&setup, 1);
    let seen = |s: &Sim| alive_in(s, View::of(Side::Defender), Side::Attacker);
    assert_eq!(seen(&s), 0);
    run(&mut s, 30, |sim, events| {
        assert_eq!(seen(sim), 0);
        assert!(events.is_empty(), "{events:?}");
    });
}

#[test]
fn the_same_seed_gives_the_same_battle() {
    let setup = river_battle();
    let hashes = |seed: u64, ticks: u32| -> Vec<u64> {
        let mut s = sim(&setup, seed);
        (0..ticks)
            .map(|_| {
                s.step(&[]);
                s.state_hash()
            })
            .collect()
    };
    let a = hashes(1, 1_200);
    assert_eq!(a, hashes(1, 1_200));
    let b = hashes(2, 200);
    assert_ne!(a[199], b[199]);

    let casualties = |seed| {
        let mut s = sim(&setup, seed);
        run(&mut s, 60, |_, _| {});
        alive(&s, Side::Attacker) + alive(&s, Side::Defender)
    };
    assert_ne!(casualties(1), casualties(2));
}

#[test]
fn blowing_the_bridge_under_a_column_kills_the_soldiers_on_it() {
    // A column of rifle squads crossing Town bridge, nobody shooting at it.
    let setup = MissionSetup::assault(
        vec![SquadGroup {
            count: 6,
            order: SquadOrder::MoveTo {
                to: vec2(340.0, 200.0),
            },
            ..holding("rifle_squad", Side::Attacker, vec2(470.0, 200.0))
        }],
        HOME,
        territory(),
    );
    let mut s = sim(&setup, 1);
    let town_bridge = s
        .map()
        .destructibles()
        .iter()
        .position(|d| d.name == "Town bridge")
        .map(|i| DestructibleId(u16::try_from(i).unwrap()))
        .unwrap();
    let on_bridge = |s: &Sim| {
        s.snapshot(View::All)
            .agents()
            .filter(|a| s.map().ground_kind_at(a.pos) == Some(GroundKind::Bridge))
            .count()
    };
    let mut ticks = 0;
    while on_bridge(&s) < 15 {
        s.step(&[]);
        ticks += 1;
        assert!(
            ticks < 120 * TICKS_PER_SECOND,
            "the column never reached the bridge"
        );
    }
    let before = alive(&s, Side::Attacker);
    let crossing = on_bridge(&s);
    let out = s.step(&[Command::new(Order::DebugDemolish {
        target: town_bridge,
    })]);
    let killed = out
        .events
        .iter()
        .filter(|e| matches!(e, PresentationEvent::Killed { .. }))
        .count();
    assert!(
        killed >= crossing,
        "{killed} of {crossing} on the bridge died"
    );
    assert_eq!(alive(&s, Side::Attacker), before - killed);
    // The survivors don't stay in the water.
    run(&mut s, 15, |_, _| {});
    let wet = s
        .snapshot(View::All)
        .agents()
        .filter(|a| s.map().ground_kind_at(a.pos) == Some(GroundKind::Water))
        .count();
    assert_eq!(wet, 0);
}

fn alive_in(s: &Sim, view: View, side: Side) -> usize {
    s.snapshot(view)
        .agents()
        .filter(|a| a.side == side as u8)
        .count()
}
