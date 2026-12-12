//! Spawning squad groups: a battle's at the start, a mission's attack when the assault
//! starts.
//!
//! A group fills cells outward from `at` (breadth-first over cells its class can enter, so
//! it never spills across a river), one agent per free cell at the cell's center plus a
//! seeded jitter of up to a quarter cell. Squads are filled one after another, so a
//! squad's agents stand together. A wide body (a vehicle) also claims the cells around it.
//! Each agent faces the group's `faces` point, give or take a seeded few degrees.

use std::collections::VecDeque;

use crate::content::{Content, MovementClass};
use crate::core::grid::{Cell, Grid};
use crate::core::math::{Scalar, vec2, wrap_angle};
use crate::core::rng::Rng;
use crate::forces::{Agent, Forces, Squad};
use crate::map::{Ground, Map};
use crate::mission::Group;
use crate::movement::flow_field::DIRECTIONS;
use crate::setup::FieldError;

/// A group must fit within this distance of `at`, m.
const MAX_SPREAD: Scalar = 200.0;
/// How far a spawned agent's heading may be off the group's `faces` point, rad.
const HEADING_JITTER: Scalar = 0.2;

/// Spawns every group, in order. The groups must already be validated; `path` names the
/// list in an error (`start.squads`).
pub fn spawn_groups(
    groups: &[Group],
    path: &str,
    content: &Content,
    map: &Map,
    rng: &mut Rng,
    forces: &mut Forces,
) -> Result<(), FieldError> {
    let ground = map.ground();
    let cell_size = map.cell_size();
    let mut taken = vec![false; ground.len()];
    for (i, group) in groups.iter().enumerate() {
        let unit_id = group.unit;
        let unit = content.unit(unit_id);
        let start = map.cell_at(group.at).expect("validated setup");
        let mut cells = Flood::new(ground, start, content.class(unit.movement), cell_size);
        let claim = claim_radius(unit.radius, cell_size);
        for _ in 0..group.count {
            let squad = forces.squads.spawn(Squad {
                front: group.front,
                ..Squad::new(unit_id, group.side, group.order)
            });
            for _ in 0..unit.squad_size {
                let Some(cell) = cells.find(|c| !taken[ground.index(*c)]) else {
                    let agents = group.count * unit.squad_size;
                    return Err(FieldError::new(
                        format!("{path}[{i}].at"),
                        format!("not enough room for {agents} agents within {MAX_SPREAD} m"),
                    ));
                };
                for y in cell.y.saturating_sub(claim)..=(cell.y + claim).min(ground.height() - 1) {
                    for x in cell.x.saturating_sub(claim)..=(cell.x + claim).min(ground.width() - 1)
                    {
                        taken[ground.index(Cell { x, y })] = true;
                    }
                }
                let jitter = vec2(rng.range_f32(-0.25, 0.25), rng.range_f32(-0.25, 0.25));
                let pos = map.cell_center(cell) + jitter * cell_size;
                let heading =
                    (group.faces - pos).angle() + rng.range_f32(-HEADING_JITTER, HEADING_JITTER);
                forces
                    .agents
                    .spawn(Agent::new(squad, pos, wrap_angle(heading), unit.health));
            }
        }
    }
    Ok(())
}

/// How many cells around its own a body claims: none for a soldier, one ring for a body
/// wider than a cell.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(super) fn claim_radius(radius: Scalar, cell_size: Scalar) -> u32 {
    ((2.0 * radius / cell_size).ceil() as u32).saturating_sub(1)
}

/// Cells reachable from a start cell, nearest first (8-connected, no corner cutting).
pub(super) struct Flood<'a> {
    ground: &'a Grid<Ground>,
    class: &'a MovementClass,
    start: Cell,
    max_cells: Scalar,
    seen: Vec<bool>,
    queue: VecDeque<Cell>,
}

impl<'a> Flood<'a> {
    pub(super) fn new(
        ground: &'a Grid<Ground>,
        start: Cell,
        class: &'a MovementClass,
        cell_size: Scalar,
    ) -> Flood<'a> {
        let mut seen = vec![false; ground.len()];
        seen[ground.index(start)] = true;
        Flood {
            ground,
            class,
            start,
            max_cells: MAX_SPREAD / cell_size,
            seen,
            queue: VecDeque::from([start]),
        }
    }

    fn passable(&self, cell: Cell) -> bool {
        self.class.passable(self.ground.get(cell).kind())
    }

    #[allow(clippy::cast_precision_loss)] // map sides are at most 1,536 cells
    fn near(&self, cell: Cell) -> bool {
        let dx = cell.x.abs_diff(self.start.x) as Scalar;
        let dy = cell.y.abs_diff(self.start.y) as Scalar;
        dx * dx + dy * dy <= self.max_cells * self.max_cells
    }
}

impl Iterator for Flood<'_> {
    type Item = Cell;

    fn next(&mut self) -> Option<Cell> {
        let cell = self.queue.pop_front()?;
        for (k, &(dx, dy)) in DIRECTIONS.iter().enumerate() {
            let Some(next) = self.ground.offset(cell, dx, dy) else {
                continue;
            };
            let corner = k % 2 == 1
                && !(self.passable(Cell {
                    x: next.x,
                    y: cell.y,
                }) && self.passable(Cell {
                    x: cell.x,
                    y: next.y,
                }));
            let i = self.ground.index(next);
            if self.seen[i] || corner || !self.passable(next) || !self.near(next) {
                continue;
            }
            self.seen[i] = true;
            self.queue.push_back(next);
        }
        Some(cell)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::ids::SquadId;
    use crate::core::math::Vec2;
    use crate::forces::{Side, SquadRef};
    use crate::setup::{MissionSetup, SquadGroup};
    use crate::testing::{TestMap, group, shipped_content};

    fn spawn(
        map: &TestMap,
        groups: Vec<SquadGroup>,
        seed: u64,
    ) -> Result<(Forces, Map), FieldError> {
        let def = map.clone().build();
        let map = Map::load(&def).unwrap();
        let content = shipped_content();
        let territory = crate::testing::defender_holds_all(&def);
        let setup = MissionSetup::assault(groups, crate::testing::HOME, territory);
        let (_, groups) = setup.validate(&content, &map)?;
        let mut forces = Forces::default();
        spawn_groups(
            &groups,
            "start.squads",
            &content,
            &map,
            &mut Rng::new(seed, 1),
            &mut forces,
        )?;
        Ok((forces, map))
    }

    fn positions(forces: &Forces) -> Vec<Vec2> {
        forces.agents.iter().map(|(_, a)| a.pos).collect()
    }

    #[test]
    fn a_group_spawns_its_squads_on_passable_cells_together() {
        let map = TestMap::open(30, 30);
        let (forces, map) =
            spawn(&map, vec![group("rifle_squad", vec2(30.0, 30.0), 3)], 1).unwrap();
        assert_eq!(forces.squads.len(), 3);
        assert_eq!(forces.agents.len(), 30);
        let squads: Vec<SquadId> = forces.squads.iter().map(|(id, _)| id).collect();
        // Store order is squad by squad.
        let order: Vec<SquadId> = forces.agents.iter().map(|(_, a)| a.squad).collect();
        assert!(
            order
                .windows(2)
                .all(|w| squads.iter().position(|s| *s == w[0])
                    <= squads.iter().position(|s| *s == w[1]))
        );
        // One agent per cell.
        let mut cells: Vec<Cell> = positions(&forces)
            .iter()
            .map(|&p| map.cell_at(p).unwrap())
            .collect();
        cells.sort();
        cells.dedup();
        assert_eq!(cells.len(), 30);
        assert_eq!(
            SquadRef::of(squads[0]),
            SquadRef {
                index: 1,
                version: 1
            }
        );
    }

    #[test]
    fn a_group_next_to_water_stays_out_of_it_and_on_its_bank() {
        let map = TestMap::rows(&[
            "....~~~~......",
            "....~~~~......",
            "....~~~~......",
            "....~~~~......",
            "....~~~~......",
        ]);
        let (forces, map) = spawn(&map, vec![group("mg_team", vec2(17.0, 5.0), 5)], 3).unwrap();
        for p in positions(&forces) {
            let cell = map.cell_at(p).unwrap();
            assert!(cell.x >= 8, "{p:?} is not on the east bank");
        }
    }

    #[test]
    fn vehicles_claim_room_around_them() {
        let (forces, _) = spawn(
            &TestMap::open(30, 30),
            vec![group("apc", vec2(30.0, 30.0), 4)],
            1,
        )
        .unwrap();
        let p = positions(&forces);
        for (i, a) in p.iter().enumerate() {
            for b in &p[i + 1..] {
                assert!((*a - *b).length() > 2.0, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn agents_spawn_facing_where_their_group_is_headed() {
        // At the west edge, ordered east; then holding at the north edge (facing the
        // middle of the map, south).
        let map = TestMap::open(60, 30);
        let mut east = group("apc", vec2(6.0, 30.0), 2);
        east.order = crate::forces::SquadOrder::MoveTo {
            to: vec2(110.0, 30.0),
        };
        let (forces, _) = spawn(&map, vec![east], 1).unwrap();
        for (_, a) in forces.agents.iter() {
            let off = crate::core::math::angle_diff(a.heading, 0.0);
            assert!(off.abs() < HEADING_JITTER + 0.1, "{}", a.heading);
        }
        let (forces, _) = spawn(&map, vec![group("rifle_squad", vec2(60.0, 4.0), 1)], 1).unwrap();
        for (_, a) in forces.agents.iter() {
            let off = crate::core::math::angle_diff(a.heading, crate::core::math::PI / 2.0);
            assert!(off.abs() < HEADING_JITTER + 0.3, "{}", a.heading);
        }
    }

    #[test]
    fn spawning_is_the_same_for_the_same_seed() {
        let map = TestMap::open(30, 30);
        let g = || {
            vec![
                group("rifle_squad", vec2(30.0, 30.0), 3),
                group("apc", vec2(30.0, 30.0), 2),
            ]
        };
        let a = positions(&spawn(&map, g(), 7).unwrap().0);
        assert_eq!(a, positions(&spawn(&map, g(), 7).unwrap().0));
        assert_ne!(a, positions(&spawn(&map, g(), 8).unwrap().0));
    }

    #[test]
    fn a_group_without_room_is_reported() {
        let map = TestMap::rows(&["..~~", "..~~"]);
        let err = spawn(&map, vec![group("rifle_squad", vec2(1.0, 1.0), 1)], 1).unwrap_err();
        assert_eq!(err.field, "start.squads[0].at");
        assert_eq!(err.problem, "not enough room for 10 agents within 200 m");
        let _ = Side::Attacker;
    }
}
