//! M4's done criterion on River town, in code: two forces fight across the river, the
//! results are plausible and deterministic, and forest and buildings block sight. Shipped
//! content and map; only the public API.

use sim::core::ids::DestructibleId;
use sim::core::math::{Vec2, vec2};
use sim::forces::{Side, SquadOrder};
use sim::map::GroundKind;
use sim::setup::SquadGroup;
use sim::vision::line_clear;
use sim::{Command, ContentDef, MapDef, Order, PresentationEvent, Setup, Sim, View};

const TICKS_PER_SECOND: u32 = 20;

fn content() -> ContentDef {
    ContentDef {
        units: serde_json::from_str(include_str!("../../../content/units.json")).unwrap(),
        weapons: serde_json::from_str(include_str!("../../../content/weapons.json")).unwrap(),
        movement: serde_json::from_str(include_str!("../../../content/movement.json")).unwrap(),
        combat: serde_json::from_str(include_str!("../../../content/combat.json")).unwrap(),
    }
}

fn river_town() -> MapDef {
    serde_json::from_str(include_str!("../../../content/maps/river-town.json")).unwrap()
}

fn river_battle() -> Setup {
    serde_json::from_str(include_str!("../../../content/debug/river-battle.json")).unwrap()
}

fn sim(setup: &Setup, seed: u64) -> Sim {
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
fn they_fight_across_the_river_and_the_defenders_trade_well() {
    let setup = river_battle();
    let (mut lost_d, mut lost_a) = (0, 0);
    for seed in 1..=4 {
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
        assert_eq!(
            fired,
            [true, true],
            "seed {seed}: both sides fire within 60 s"
        );
        let after_60 = [alive(&s, Side::Defender), alive(&s, Side::Attacker)];
        assert!(
            after_60[0] < start[0] && after_60[1] < start[1],
            "seed {seed}"
        );
        run(&mut s, 60, |_, _| {});
        lost_d += start[0] - alive(&s, Side::Defender);
        lost_a += start[1] - alive(&s, Side::Attacker);
    }
    #[allow(clippy::cast_precision_loss)]
    let ratio = lost_a as f32 / lost_d.max(1) as f32;
    assert!(
        ratio >= 1.5,
        "attackers lost {lost_a}, defenders {lost_d}: {ratio}"
    );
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
                let blocks = sim.content().combat().sight_blockers();
                assert!(line_clear(sim.map().ground(), blocks, from, to));
            }
        }
    });
    assert!(shots > 100, "{shots}");
}

#[test]
fn the_forest_hides_a_squad_deep_in_it() {
    // A defender on the west bank; an attacker 46 m deep in the South woods, 100 m away.
    let setup = Setup {
        squads: vec![
            holding("rifle_squad", Side::Defender, vec2(370.0, 320.0)),
            holding("rifle_squad", Side::Attacker, vec2(470.0, 320.0)),
        ],
    };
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
    let setup = Setup {
        squads: vec![SquadGroup {
            count: 6,
            order: SquadOrder::MoveTo {
                to: vec2(340.0, 200.0),
            },
            ..holding("rifle_squad", Side::Attacker, vec2(470.0, 200.0))
        }],
    };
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
