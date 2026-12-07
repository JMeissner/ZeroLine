//! Prep and structures through the full pipeline (M6's done criterion, in code): squads
//! spread over the zones they're deployed into and go back to them after a fall back;
//! sandbags win fights, roadblocks turn vehicles away, minefields bleed an attack before
//! it reaches the line. As with the matchups, the numbers encode the intent.

use crate::behavior::SquadState;
use crate::core::events::{Build, EventQueue};
use crate::core::grid::{Cell, CellRect};
use crate::core::ids::SquadId;
use crate::core::math::{Scalar, Vec2, vec2};
use crate::forces::{Side, SquadOrder};
use crate::map::GroundKind;
use crate::orders::{Command, Order, Place};
use crate::output::PresentationEvent;
use crate::testing::{TestMap, TestWorld, at, rect, refresh, step};
use crate::tests::matchups::{alive, setup, share, tally};
use crate::world::World;
use crate::zones::{self, ZoneRef};

const TICKS_PER_SECOND: u32 = 20;

/// Places a structure of `side` with its top-left cell at `(x, y)`, as `map::build` does.
pub(crate) fn place(w: &mut World, id: &str, side: Side, x: u32, y: u32, turned: bool) {
    let def = w.content.structure_id(id).unwrap();
    let (width, height) = w.content.structure(def).size(turned);
    let mut builds = EventQueue::default();
    let area = CellRect {
        min: Cell { x, y },
        max: Cell {
            x: x + width - 1,
            y: y + height - 1,
        },
    };
    builds.push(Build {
        def,
        side,
        footprint: crate::testing::footprint(&w.content, def, area),
        start: crate::core::events::StructureStart::Placed,
    });
    crate::map::build(
        &mut w.map,
        &w.content,
        &builds,
        &EventQueue::default(),
        &EventQueue::default(),
        &EventQueue::default(),
        &mut w.events.map_changed,
    );
    // The change reaches the flow fields and the sight grid in the next step, as a
    // structure built by a command does.
    refresh(w);
}

fn run(w: &mut World, seconds: u32) {
    for _ in 0..seconds * TICKS_PER_SECOND {
        step(w, &[]);
    }
}

fn positions(w: &World, squad: SquadId) -> Vec<Vec2> {
    w.forces
        .agents
        .of_squad(squad)
        .map(|(_, a)| a.pos)
        .collect()
}

fn inside(p: Vec2, (min, max): (Vec2, Vec2), margin: Scalar) -> bool {
    p.x >= min.x - margin && p.x <= max.x + margin && p.y >= min.y - margin && p.y <= max.y + margin
}

#[test]
fn three_squads_deployed_into_one_zone_spread_over_three_shares() {
    let mut w = TestWorld::shipped()
        .map(TestMap::open(60, 30))
        .prep(1000, rect(0, 0, 60, 30))
        .build();
    let rifles = w.content.unit_id("rifle_squad").unwrap();
    let area = rect(10, 10, 30, 3);
    let first = ZoneRef {
        index: 1,
        version: 1,
    };
    let deploy = |to| Command::new(Order::Deploy { unit: rifles, to });
    let out = step(
        &mut w,
        &[
            deploy(Place::NewZone { area }),
            deploy(Place::Zone { zone: first }),
            deploy(Place::Zone { zone: first }),
        ],
    );
    assert!(out.events.is_empty(), "{:?}", out.events);
    run(&mut w, 15);
    let (zone, _) = w.zones.iter().next().unwrap();
    let shares = zones::shares_of(zone, &w.zones, &w.forces.squads, &w.content);
    assert_eq!(shares.len(), 3);
    let spacing = w.content.spacing_of(rifles);
    let mut all: Vec<Vec2> = Vec::new();
    for (squad, share) in &shares {
        let bounds = zones::bounds(*share, w.map.cell_size());
        for p in positions(&w, *squad) {
            assert!(
                inside(p, bounds, 0.05),
                "{p:?} is outside its share {share:?}"
            );
            all.push(p);
        }
        assert_eq!(
            w.forces.squads.get(*squad).unwrap().state,
            SquadState::Holding
        );
    }
    assert_eq!(all.len(), 30);
    for (i, p) in all.iter().enumerate() {
        for q in &all[i + 1..] {
            assert!((*p - *q).length() >= spacing - 0.05, "{p:?} {q:?}");
        }
    }
}

#[test]
fn a_second_squad_in_a_zone_makes_the_first_walk_to_its_narrower_share() {
    let mut w = TestWorld::shipped()
        .map(TestMap::open(60, 30))
        .prep(1000, rect(0, 0, 60, 30))
        .build();
    let rifles = w.content.unit_id("rifle_squad").unwrap();
    let area = rect(10, 10, 30, 2);
    step(
        &mut w,
        &[Command::new(Order::Deploy {
            unit: rifles,
            to: Place::NewZone { area },
        })],
    );
    run(&mut w, 5);
    let (first, _) = w.forces.squads.iter().next().unwrap();
    // Spread over the whole 60 m.
    let xs: Vec<Scalar> = positions(&w, first).iter().map(|p| p.x).collect();
    assert!(xs.iter().copied().fold(0.0, Scalar::max) > 65.0, "{xs:?}");
    step(
        &mut w,
        &[Command::new(Order::Deploy {
            unit: rifles,
            to: Place::Zone {
                zone: ZoneRef {
                    index: 1,
                    version: 1,
                },
            },
        })],
    );
    run(&mut w, 30);
    // Now the west half (20–50 m).
    for p in positions(&w, first) {
        assert!(p.x < 50.5, "{p:?}");
    }
}

#[test]
fn a_squad_that_falls_back_returns_to_its_share_and_holds_there() {
    let mut w = TestWorld::shipped()
        .map(TestMap::open(100, 30))
        .prep(1000, rect(0, 0, 100, 30))
        .build();
    let rifles = w.content.unit_id("rifle_squad").unwrap();
    let area = rect(60, 10, 10, 3);
    step(
        &mut w,
        &[Command::new(Order::Deploy {
            unit: rifles,
            to: Place::NewZone { area },
        })],
    );
    run(&mut w, 3);
    let (squad, _) = w.forces.squads.iter().next().unwrap();
    {
        let s = w.forces.squads.get_mut(squad).unwrap();
        s.morale = 0.4;
        s.state = SquadState::FallingBack {
            since: w.clock,
            to: crate::territory::Rally::Home,
        };
    }
    // It goes toward the rally point at the west edge…
    let start = w.rosters.get(squad).unwrap().centroid;
    run(&mut w, 6);
    let centroid = w.rosters.get(squad).unwrap().centroid;
    assert!(centroid.x < start.x - 5.0, "{start:?} → {centroid:?}");
    // …and, rallied, back to its zone, where it holds (not at the rally point).
    let mut rallied = false;
    for _ in 0..120 * TICKS_PER_SECOND {
        let out = step(&mut w, &[]);
        rallied |= out
            .events
            .iter()
            .any(|e| matches!(e, PresentationEvent::SquadRallied { .. }));
        if rallied && w.forces.squads.get(squad).unwrap().state == SquadState::Holding {
            break;
        }
    }
    assert!(rallied);
    run(&mut w, 15);
    let s = w.forces.squads.get(squad).unwrap();
    assert_eq!(s.state, SquadState::Holding);
    let bounds = zones::bounds(area, w.map.cell_size());
    for p in positions(&w, squad) {
        assert!(inside(p, bounds, 0.05), "{p:?}");
    }
}

#[test]
fn erasing_a_zone_in_the_assault_leaves_its_squad_holding_where_it_stands() {
    let mut w = TestWorld::shipped()
        .map(TestMap::open(60, 30))
        .prep(1000, rect(0, 0, 60, 30))
        .build();
    let rifles = w.content.unit_id("rifle_squad").unwrap();
    let zone = ZoneRef {
        index: 1,
        version: 1,
    };
    step(
        &mut w,
        &[
            Command::new(Order::Deploy {
                unit: rifles,
                to: Place::NewZone {
                    area: rect(10, 10, 10, 3),
                },
            }),
            Command::new(Order::StartAssault),
        ],
    );
    run(&mut w, 3);
    let (squad, _) = w.forces.squads.iter().next().unwrap();
    let before = positions(&w, squad);
    step(&mut w, &[Command::new(Order::EraseZone { zone })]);
    run(&mut w, 5);
    assert_eq!(w.forces.squads.get(squad).unwrap().order, SquadOrder::Hold);
    for (a, b) in before.iter().zip(positions(&w, squad)) {
        assert!((*a - b).length() < 1.0, "{a:?} {b:?}");
    }
}

#[test]
fn sandbags_win() {
    // The defender's line (x = 40 m, y = 31–49 m) stands on sandbags: three turned
    // sandbag positions over cells x = 20, y = 15–26.
    let (wins, _) = tally(
        |seed| {
            let mut w = setup(
                TestMap::open(150, 40),
                "rifle_squad",
                "rifle_squad",
                100.0,
                seed,
            );
            for y in [15, 19, 23] {
                place(&mut w, "sandbags", Side::Defender, 20, y, true);
            }
            w
        },
        180,
    );
    assert!(share(wins[0]) >= 0.7, "{wins:?}");
}

/// A river over columns 30–33, with a bridge at row 10 and another at row 60 (100 m
/// south); a roadblock on the north one.
fn two_bridges() -> World {
    let row = format!("{}{}{}", ".".repeat(30), "~".repeat(4), ".".repeat(36));
    let map = TestMap::rows(&vec![row.as_str(); 75])
        .bridge("North", rect(30, 10, 4, 1))
        .bridge("South", rect(30, 60, 4, 1));
    let mut w = TestWorld::shipped()
        .map(map)
        .squad(
            "apc",
            Side::Attacker,
            SquadOrder::MoveTo {
                to: at(120.0, 21.0),
            },
            &[at(20.0, 15.0), at(20.0, 27.0)],
        )
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::MoveTo {
                to: at(120.0, 21.0),
            },
            &crate::tests::matchups::line(10.0, 21.0, 10),
        )
        .build();
    place(&mut w, "roadblock", Side::Defender, 30, 10, false);
    w
}

#[test]
fn vehicles_go_round_a_roadblock_and_soldiers_climb_over_it() {
    let mut w = two_bridges();
    assert_eq!(
        w.map.ground().get(Cell { x: 31, y: 10 }).kind(),
        GroundKind::Roadblock
    );
    let squads: Vec<SquadId> = w.forces.squads.iter().map(|(id, _)| id).collect();
    let (armor, rifles) = (squads[0], squads[1]);
    let north = |p: Vec2| p.y < 30.0 && (60.0..=68.0).contains(&p.x);
    let south = |p: Vec2| p.y > 110.0 && (60.0..=68.0).contains(&p.x);
    let (mut armor_south, mut armor_north, mut rifles_north) = (false, false, false);
    for _ in 0..150 * TICKS_PER_SECOND {
        step(&mut w, &[]);
        for p in positions(&w, armor) {
            armor_south |= south(p);
            armor_north |= north(p);
        }
        rifles_north |= positions(&w, rifles).into_iter().any(north);
    }
    assert!(armor_south && !armor_north);
    assert!(rifles_north);
    for p in positions(&w, armor)
        .into_iter()
        .chain(positions(&w, rifles))
    {
        assert!(p.x > 70.0, "{p:?} hasn't crossed");
    }
}

#[test]
fn a_minefield_bleeds_an_attack_before_it_reaches_the_line() {
    // The defender holds at x = 40 m; the attack starts at x = 280 m and assaults across a
    // minefield over x = 180–196 m, beyond the defender's rifles (120 m).
    let mut mines_before_contact = 0;
    let mut lost_before_contact = 0;
    let mut shaken_before_contact = 0;
    for seed in 1..=20 {
        let mut w = TestWorld::shipped()
            .seed(seed)
            .map(TestMap::open(150, 40))
            .squad(
                "rifle_squad",
                Side::Defender,
                SquadOrder::Hold,
                &crate::tests::matchups::line(40.0, 40.0, 10),
            )
            .squad(
                "rifle_squad",
                Side::Attacker,
                SquadOrder::Assault { to: at(40.0, 36.0) },
                &crate::tests::matchups::line(280.0, 36.0, 10),
            )
            .squad(
                "rifle_squad",
                Side::Attacker,
                SquadOrder::Assault { to: at(40.0, 44.0) },
                &crate::tests::matchups::line(286.0, 44.0, 10),
            )
            .build();
        place(&mut w, "minefield", Side::Defender, 90, 16, false);
        let mut shaken = false;
        for _ in 0..120 * TICKS_PER_SECOND {
            let out = step(&mut w, &[]);
            let contact = out
                .events
                .iter()
                .any(|e| matches!(e, PresentationEvent::Shot { .. }));
            if contact {
                break;
            }
            mines_before_contact += out
                .events
                .iter()
                .filter(|e| matches!(e, PresentationEvent::Explosion { .. }))
                .count();
            // A blast kills whoever it suppresses; the rest feel the losses.
            shaken |= w
                .forces
                .squads
                .iter()
                .any(|(_, s)| s.side == Side::Attacker && s.morale < 0.9);
        }
        lost_before_contact += 20 - alive(&w, Side::Attacker);
        shaken_before_contact += u32::from(shaken);
    }
    assert!(mines_before_contact >= 20, "{mines_before_contact} mines");
    assert!(
        lost_before_contact >= 20,
        "{lost_before_contact} attackers lost"
    );
    assert!(shaken_before_contact >= 15, "{shaken_before_contact} of 20");
}

#[test]
fn defenders_walking_over_their_own_field_set_off_nothing() {
    let mut w = TestWorld::shipped()
        .map(TestMap::open(150, 40))
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::MoveTo {
                to: at(260.0, 40.0),
            },
            &crate::tests::matchups::line(150.0, 40.0, 10),
        )
        .build();
    place(&mut w, "minefield", Side::Defender, 90, 16, false);
    for _ in 0..90 * TICKS_PER_SECOND {
        let out = step(&mut w, &[]);
        assert!(
            !out.events
                .iter()
                .any(|e| matches!(e, PresentationEvent::Explosion { .. })),
            "a mine went off under its own side"
        );
    }
    assert_eq!(w.map.structures().len(), 1);
    let _ = vec2(0.0, 0.0);
}
