//! Engineers build lines and minefields during the assault, cell by cell, in reach and
//! unpinned only.

use super::*;
use crate::core::grid::Cell;
use crate::core::math::Vec2;
use crate::forces::{Side, SquadRef};
use crate::map::{Ground, GroundKind, StructureState};
use crate::orders::{Command, Layout, Order};
use crate::output::PresentationEvent;
use crate::testing::{TestMap, TestWorld, at, step};
use crate::world::World;

/// 80 × 40 m: sector W (the defender's) west of x = 40 m, E (the attacker's) east of it.
fn map() -> TestMap {
    let sectors = format!("{}{}", "W".repeat(20), "E".repeat(20));
    TestMap::open(40, 20).sectors(&vec![sectors.as_str(); 20])
}

/// A squad of `unit` for the defender, standing at `soldiers`, in the assault.
fn world(unit: &str, soldiers: &[Vec2]) -> World {
    TestWorld::shipped()
        .map(map())
        .attacker_holds(&['E'])
        .squad(unit, Side::Defender, SquadOrder::Hold, soldiers)
        .build()
}

/// Six engineers around (21, 21) m, by the cell (10, 10).
fn engineers() -> Vec<Vec2> {
    (0..6u8)
        .map(|i| at(20.0 + f32::from(i % 3), 20.0 + f32::from(i / 3)))
        .collect()
}

fn squad(w: &World) -> SquadRef {
    w.forces
        .squads
        .iter()
        .map(|(id, _)| SquadRef::of(id))
        .next()
        .unwrap()
}

fn trench(w: &World, from: Cell, to: Cell) -> Command {
    Command::new(Order::Construct {
        squad: squad(w),
        structure: w.content.structure_id("trench").unwrap(),
        layout: Layout::Line { from, to },
    })
}

fn rejected(w: &mut World, command: Command) -> Vec<String> {
    step(w, &[command])
        .events
        .into_iter()
        .filter_map(|e| match e {
            PresentationEvent::CommandRejected { reason, .. } => Some(reason),
            _ => None,
        })
        .collect()
}

fn dug(w: &World, cell: Cell) -> bool {
    w.map.ground().get(cell).kind() == GroundKind::Trench
}

fn c(x: u32, y: u32) -> Cell {
    Cell { x, y }
}

#[test]
fn engineers_dig_a_trench_cell_by_cell_and_it_stands_when_done() {
    let mut w = world("engineers", &engineers());
    let lay = trench(&w, c(10, 10), c(13, 10));
    assert_eq!(rejected(&mut w, lay), [""; 0]);
    // A site of 4 cells; nothing dug yet, and it cost nothing.
    assert!(matches!(
        w.map.structures().iter().next().unwrap().1.state,
        StructureState::Site { .. }
    ));
    assert!(!dug(&w, c(10, 10)));
    // 60 soldier-seconds a cell: 6 engineers dig one in 10 s (200 ticks), walking along.
    for _ in 0..220 {
        step(&mut w, &[]);
    }
    assert!(
        dug(&w, c(10, 10)) && !dug(&w, c(12, 10)),
        "first cell first"
    );
    for _ in 0..800 {
        step(&mut w, &[]);
    }
    assert!((10..=13).all(|x| dug(&w, c(x, 10))));
    assert!(matches!(
        w.map.structures().iter().next().unwrap().1.state,
        StructureState::Standing { .. }
    ));
    // Done: they hold.
    assert!(matches!(
        w.forces.squads.iter().next().unwrap().1.order,
        SquadOrder::Construct { .. }
    ));
    assert_eq!(
        w.map
            .next_to_build(c(10, 10), c(13, 10), Side::Defender, &w.content),
        None
    );
}

#[test]
fn only_engineers_in_reach_and_not_pinned_work_and_only_in_the_assault() {
    let mut w = world("engineers", &engineers());
    let lay = trench(&w, c(10, 10), c(13, 10));
    step(&mut w, &[lay]);
    let reads = |w: &World, phase| {
        let mut out = EventQueue::default();
        work(
            &Reads {
                squads: &w.forces.squads,
                rosters: &w.rosters,
                agents: &w.forces.agents,
                map: &w.map,
                content: &w.content,
                phase,
            },
            &mut out,
        );
        out.iter().map(|q| q.ticks).sum::<u32>()
    };
    assert_eq!(reads(&w, w.phase), 6);
    assert_eq!(reads(&w, crate::mission::Phase::Prep), 0);
    let ids: Vec<_> = w.forces.agents.iter().map(|(id, _)| id).collect();
    w.forces.agents.get_mut(ids[0]).unwrap().suppression = 1.0;
    w.forces.agents.get_mut(ids[1]).unwrap().pos = at(60.0, 20.0);
    assert_eq!(reads(&w, w.phase), 4);
}

#[test]
fn building_is_refused_in_prep_to_others_than_engineers_and_on_enemy_ground() {
    let mut w = world("rifle_squad", &engineers());
    let lay = trench(&w, c(10, 10), c(13, 10));
    assert_eq!(rejected(&mut w, lay), ["Rifle squad can't build"]);
    let mut w = world("engineers", &engineers());
    let lay = trench(&w, c(18, 10), c(23, 10));
    assert_eq!(rejected(&mut w, lay), ["The enemy holds that ground"]);
    // A structure with no `work` can only be bought in prep.
    let mut w = TestWorld::shipped()
        .map(map())
        .attacker_holds(&['E'])
        .tune(|c| {
            for s in &mut c.structures {
                if s.id == "minefield" {
                    s.work = None;
                }
            }
        })
        .squad("engineers", Side::Defender, SquadOrder::Hold, &engineers())
        .build();
    let minefield = Command::new(Order::Construct {
        squad: squad(&w),
        structure: w.content.structure_id("minefield").unwrap(),
        layout: Layout::Piece {
            at: c(4, 4),
            turned: false,
        },
    });
    assert_eq!(
        rejected(&mut w, minefield),
        ["Minefield can't be built now"]
    );
    let mut prep = TestWorld::shipped()
        .map(map())
        .prep(
            300,
            crate::map::CellArea {
                x: 0,
                y: 0,
                width: 20,
                height: 20,
            },
        )
        .squad("engineers", Side::Defender, SquadOrder::Hold, &engineers())
        .build();
    let command = trench(&prep, c(10, 10), c(13, 10));
    assert_eq!(
        rejected(&mut prep, command),
        ["Build in prep with the budget; engineers build in the assault"]
    );
}

#[test]
fn a_site_given_up_in_the_assault_is_gone_and_nothing_comes_back() {
    let mut w = world("engineers", &engineers());
    let lay = trench(&w, c(10, 10), c(13, 10));
    step(&mut w, &[lay]);
    let budget = w.supplies.stock(Side::Defender);
    let site = w.map.structures().iter().next().unwrap().0;
    let give_up = Command::new(Order::RemoveStructure {
        structure: crate::map::StructureRef::of(site),
    });
    assert_eq!(rejected(&mut w, give_up), [""; 0]);
    assert!(w.map.structures().is_empty());
    assert_eq!(w.supplies.stock(Side::Defender), budget);
    assert!(!matches!(
        *w.map.ground().get(c(10, 10)),
        Ground::Structure { .. }
    ));
}

#[test]
fn engineers_at_work_read_building_and_the_cell_shows_how_far_it_is() {
    let mut w = world("engineers", &engineers());
    let lay = trench(&w, c(10, 10), c(13, 10));
    step(&mut w, &[lay]);
    // Half a cell: 100 of the 200 ticks 6 engineers take.
    for _ in 0..100 {
        step(&mut w, &[]);
    }
    let status = |w: &World| {
        let (id, _) = w.forces.squads.iter().next().unwrap();
        crate::testing::summaries(w)[id].status
    };
    assert_eq!(status(&w), crate::behavior::SquadStatus::Building);
    let view = crate::output::snapshot(&w, crate::output::View::of(Side::Defender));
    let site = view.structures().next().unwrap();
    assert_eq!(site.built, 0);
    assert!(
        (20_000..45_000).contains(&site.progress),
        "{}",
        site.progress
    );
    // Pinned, they don't build.
    let ids: Vec<_> = w.forces.agents.iter().map(|(id, _)| id).collect();
    for id in ids {
        w.forces.agents.get_mut(id).unwrap().suppression = 1.0;
    }
    assert_ne!(status(&w), crate::behavior::SquadStatus::Building);
}

#[test]
fn engineers_lay_an_anti_tank_field_that_arms_once_all_its_mines_are_down() {
    let mut w = world("engineers", &engineers());
    let def = w.content.structure_id("at_mines").unwrap();
    let kind = w.content.structure(def).clone();
    let lay = Command::new(Order::Construct {
        squad: squad(&w),
        structure: def,
        layout: Layout::Piece {
            at: c(8, 8),
            turned: false,
        },
    });
    assert_eq!(rejected(&mut w, lay), [] as [String; 0]);
    let (id, _) = w.map.structures().iter().next().unwrap();
    let site = *w.map.structure(id).unwrap();
    assert!(matches!(site.state, StructureState::Site { .. }));
    assert_eq!(site.charges(), 0);
    // A shell on the site leaves it: mines have no hit points to wear down.
    let mut shells = crate::core::events::EventQueue::default();
    shells.push(crate::core::events::Explosion {
        area: crate::core::events::BlastArea::Circle {
            at: at(22.0, 20.0),
            radius: 8.0,
        },
        damage: 0.0,
        suppression: 0.0,
        structure_damage: 500.0,
        from: crate::core::events::Blast::Demolition,
    });
    crate::map::demolish(
        &mut w.map,
        &w.content,
        &crate::core::events::EventQueue::default(),
        &mut crate::core::events::EventQueue::default(),
        &mut shells,
        &mut crate::core::events::EventQueue::default(),
        &mut crate::core::events::EventQueue::default(),
    );
    assert!(w.map.structure(id).is_some());
    // Laid cell by cell, none of its mines live until the last is down.
    let mut laid = 0;
    let mut seconds = 0;
    while seconds < 300 {
        for _ in 0..20 {
            step(&mut w, &[]);
        }
        seconds += 1;
        let s = *w.map.structure(id).unwrap();
        if let StructureState::Armed { charges } = s.state {
            assert_eq!(charges, kind.mines().unwrap().charges);
            break;
        }
        assert_eq!(s.charges(), 0);
        assert!(s.built(&kind) >= laid, "the work never goes back");
        laid = s.built(&kind);
    }
    // 24 cells of 7.5 soldier-seconds for six engineers, spread over the field: 30 s.
    assert!((29..=40).contains(&seconds), "{seconds} s");
    assert!(laid > 12, "the cells went down one by one");
}

#[test]
fn engineers_lay_a_minefield_in_about_half_a_minute() {
    let mut w = world("engineers", &engineers());
    let def = w.content.structure_id("minefield").unwrap();
    let kind = w.content.structure(def).clone();
    let lay = Command::new(Order::Construct {
        squad: squad(&w),
        structure: def,
        layout: Layout::Piece {
            at: c(6, 6),
            turned: false,
        },
    });
    assert_eq!(rejected(&mut w, lay), [] as [String; 0]);
    let (id, _) = w.map.structures().iter().next().unwrap();
    let mut seconds = 0;
    while seconds < 300 {
        for _ in 0..20 {
            step(&mut w, &[]);
        }
        seconds += 1;
        if let StructureState::Armed { charges } = w.map.structure(id).unwrap().state {
            assert_eq!(charges, kind.mines().unwrap().charges);
            break;
        }
    }
    // 64 cells of 2.8 soldier-seconds for six engineers, spread over the field: 30 s, not
    // the walks from row to row.
    assert!((29..=40).contains(&seconds), "{seconds} s");
}
