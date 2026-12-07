//! A blast in a trench runs along it: far down a straight one, stopped by a sharp corner.

use super::*;
use crate::core::events::{Blast, BlastArea, Build};
use crate::core::ids::AgentId;
use crate::core::math::vec2;
use crate::forces::{Side, SquadOrder};
use crate::map::Footprint;
use crate::testing::{TestMap, TestWorld};
use crate::world::World;

const DAMAGE: Scalar = 70.0;

fn c(x: u32, y: u32) -> Cell {
    Cell { x, y }
}

/// The centre of cell `(x, y)`, m (cells of 2 m).
#[allow(clippy::cast_precision_loss)]
fn mid(x: u32, y: u32) -> Vec2 {
    vec2(x as Scalar * 2.0 + 1.0, y as Scalar * 2.0 + 1.0)
}

/// An open field with attackers standing at these cells, and these trenches dug.
fn world(soldiers: &[(u32, u32)], trenches: &[(Cell, Cell)]) -> World {
    let at: Vec<Vec2> = soldiers.iter().map(|&(x, y)| mid(x, y)).collect();
    let mut w = TestWorld::shipped()
        .map(TestMap::open(80, 40))
        .squad("rifle_squad", Side::Attacker, SquadOrder::Hold, &at)
        .build();
    let def = w.content.structure_id("trench").unwrap();
    let mut builds = EventQueue::default();
    for &(from, to) in trenches {
        for (piece, _) in w.content.structure(def).pieces(Footprint::line(from, to)) {
            builds.push(Build {
                def,
                side: Side::Defender,
                footprint: piece,
                start: crate::core::events::StructureStart::Placed,
            });
        }
    }
    crate::map::build(
        &mut w.map,
        &w.content,
        &builds,
        &EventQueue::default(),
        &EventQueue::default(),
        &EventQueue::default(),
        &mut EventQueue::default(),
    );
    w
}

/// A shell of radius 3 m at the centre of cell `(x, y)`: the damage each soldier takes (in
/// the order they were placed; 0 for none), and the stretches it ran.
fn shell(w: &World, x: u32, y: u32) -> (Vec<Scalar>, Vec<(Vec2, Vec2)>) {
    let mut explosions = EventQueue::default();
    explosions.push(Explosion {
        area: BlastArea::Circle {
            at: mid(x, y),
            radius: 3.0,
        },
        damage: DAMAGE,
        suppression: 0.5,
        structure_damage: 0.0,
        from: Blast::Mine { structure: 0 },
    });
    let mut hits = EventQueue::default();
    let mut out = EventQueue::default();
    crate::combat::explode(
        &w.spatial,
        &w.map,
        &w.content,
        &explosions,
        &EventQueue::default(),
        &mut hits,
        &mut out,
    );
    let ids: Vec<AgentId> = w.forces.agents.iter().map(|(id, _)| id).collect();
    let damage = ids
        .iter()
        .map(|&id| {
            hits.iter()
                .filter(|h| h.target == id)
                .map(|h| h.damage)
                .sum()
        })
        .collect();
    let runs = out
        .iter()
        .filter_map(|e| match *e {
            PresentationEvent::Channel { from, to } => Some((from, to)),
            _ => None,
        })
        .collect();
    (damage, runs)
}

/// What the trench carries `d` m from the blast.
fn carried(d: Scalar) -> Scalar {
    DAMAGE * 0.8 * (1.0 - d / 30.0)
}

fn close(a: &[Scalar], b: &[Scalar]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3)
}

#[test]
fn a_straight_trench_carries_the_blast_far_and_weaker_the_farther() {
    // 20 cells along x (pieces of 6, 6, 6 and 2); soldiers in it 0, 8, 16, 24 and 32 m from
    // the shell (past its reach of 30), and one beside it, out of the blast.
    let w = world(
        &[(10, 10), (14, 10), (18, 10), (22, 10), (26, 10), (14, 12)],
        &[(c(8, 10), c(27, 10))],
    );
    let (damage, runs) = shell(&w, 10, 10);
    assert!(
        close(
            &damage,
            &[DAMAGE, carried(8.0), carried(16.0), carried(24.0), 0.0, 0.0]
        ),
        "{damage:?}"
    );
    // Back to the near end; on through the first three pieces, not into the last.
    assert_eq!(runs.len(), 1 + 3);
}

#[test]
fn a_sharp_corner_stops_it_and_a_slight_bend_does_not() {
    // On from the end at (14, 10): straight down (90°), or bending by about 20°.
    let corner = world(
        &[(14, 16)],
        &[(c(5, 10), c(14, 10)), (c(14, 10), c(14, 25))],
    );
    let (damage, _) = shell(&corner, 9, 10);
    assert!(close(&damage, &[0.0]), "{damage:?}");
    let on = crate::core::line::line_cells(c(14, 10), c(25, 14))[8];
    let bend = world(
        &[(on.x, on.y)],
        &[(c(5, 10), c(14, 10)), (c(14, 10), c(25, 14))],
    );
    let (damage, _) = shell(&bend, 9, 10);
    assert!(damage[0] > 0.0 && damage[0] < carried(10.0), "{damage:?}");
}

#[test]
fn a_zig_zag_keeps_the_blast_to_one_leg() {
    // Legs of 6 cells, turning 90° each way.
    let w = world(
        &[(7, 10), (10, 12), (13, 10)],
        &[
            (c(2, 10), c(7, 10)),
            (c(7, 10), c(7, 12)),
            (c(7, 12), c(13, 12)),
            (c(13, 12), c(13, 10)),
        ],
    );
    let (damage, _) = shell(&w, 4, 10);
    assert!(damage[0] > 0.0, "{damage:?}");
    assert!(close(&damage[1..], &[0.0, 0.0]), "{damage:?}");
}

#[test]
fn a_shell_beside_the_trench_does_not_run_along_it() {
    let w = world(&[(14, 10)], &[(c(5, 10), c(24, 10))]);
    let (damage, runs) = shell(&w, 10, 12);
    assert!(close(&damage, &[0.0]), "{damage:?}");
    assert_eq!(runs, []);
}

#[test]
fn in_a_trench_being_dug_it_runs_only_as_far_as_it_is_dug() {
    // A site of 8 cells along x (pieces of 6 and 2) with its first 4 cells dug; soldiers on
    // a dug cell and on one not dug yet.
    let mut w = world(&[(12, 10), (15, 10)], &[]);
    let def = w.content.structure_id("trench").unwrap();
    let kind = w.content.structure(def).clone();
    let mut builds = EventQueue::default();
    for (piece, _) in kind.pieces(Footprint::line(c(10, 10), c(17, 10))) {
        builds.push(Build {
            def,
            side: Side::Defender,
            footprint: piece,
            start: crate::core::events::StructureStart::Site,
        });
    }
    crate::map::build(
        &mut w.map,
        &w.content,
        &builds,
        &EventQueue::default(),
        &EventQueue::default(),
        &EventQueue::default(),
        &mut EventQueue::default(),
    );
    let site = w.map.structures().iter().next().unwrap().0;
    let mut work = EventQueue::default();
    work.push(crate::core::events::Work {
        site,
        ticks: kind.work.unwrap().0 * 4,
    });
    crate::map::build(
        &mut w.map,
        &w.content,
        &EventQueue::default(),
        &EventQueue::default(),
        &work,
        &EventQueue::default(),
        &mut EventQueue::default(),
    );
    let (damage, _) = shell(&w, 10, 10);
    assert!(damage[0] > 0.0 && damage[0] < DAMAGE, "{damage:?}");
    assert!(close(&damage[1..], &[0.0]), "{damage:?}");
}

#[test]
fn the_same_shells_hurt_a_zig_zag_less_than_a_straight_trench() {
    // Lines of the same front, a soldier on every cell; four shells on the trench, each 5
    // cells along it.
    let straight = [(c(5, 10), c(24, 10))];
    let zig_zag = [
        (c(5, 10), c(9, 14)),
        (c(9, 14), c(13, 10)),
        (c(13, 10), c(17, 14)),
        (c(17, 14), c(21, 10)),
    ];
    let total = |trenches: &[(Cell, Cell)]| {
        let mut cells: Vec<Cell> = Vec::new();
        for &(a, b) in trenches {
            for cell in crate::core::line::line_cells(a, b) {
                if !cells.contains(&cell) {
                    cells.push(cell);
                }
            }
        }
        let soldiers: Vec<(u32, u32)> = cells.iter().map(|c| (c.x, c.y)).collect();
        let w = world(&soldiers, trenches);
        [3, 8, 13, 18]
            .iter()
            .map(|&i| {
                let (damage, _) = shell(&w, cells[i].x, cells[i].y);
                damage.iter().sum::<Scalar>()
            })
            .sum::<Scalar>()
    };
    let (line, zig) = (total(&straight), total(&zig_zag));
    // The blasts themselves hit as many either way; only the runs along the trench differ.
    assert!(zig < 0.9 * line, "zig-zag {zig}, straight {line}");
}
