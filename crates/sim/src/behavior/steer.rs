//! Steering: each agent's `heading` and `desired` velocity, from its squad's order, the
//! flow field, its unit's speed and the ground it stands on.
//!
//! - On ground its class can't enter (a blown bridge), it wades toward the nearest cell it
//!   can, whatever its order.
//! - Holding, or with no route, it wants to stand still (separation still moves it).
//! - Moving, it aims a few cells ahead along the field, so paths aren't gridded. Inside its
//!   squad's formation at the target, with a clear line to the squad's slot (`Arrivals`), it
//!   walks straight there, and within the slot's radius it slows linearly to a stop.
//!
//! Its heading turns toward what it wants at a limited rate, and it moves along its
//! heading, slower the further that is from where it wants to go.

use slotmap::SecondaryMap;

use crate::behavior::arrival::{Arrivals, Slot, clear};
use crate::content::{Content, MovementClass, Unit};
use crate::core::clock::TICK_SECONDS;
use crate::core::grid::Cell;
use crate::core::ids::SquadId;
use crate::core::math::{Scalar, Vec2, angle_diff, vec2, wrap_angle};
use crate::forces::{Agent, Agents, SquadOrder, Squads};
use crate::map::Map;
use crate::movement::escape::Escape;
use crate::movement::flow_field::{DIRECTIONS, FlowField, GOAL};
use crate::movement::flow_fields::{FlowFields, key_of};

/// What a squad's agents steer by this tick.
struct Plan<'a> {
    unit: &'a Unit,
    class: &'a MovementClass,
    escape: &'a Escape,
    aim: Aim<'a>,
}

enum Aim<'a> {
    Hold,
    MoveTo {
        slot: Slot,
        /// `None` only if the cache doesn't have the field yet.
        field: Option<&'a FlowField>,
    },
}

pub fn steer(
    agents: &mut Agents,
    squads: &Squads,
    fields: &FlowFields,
    map: &Map,
    content: &Content,
) {
    let steering = content.steering();
    let max_turn = steering.turn_rate * TICK_SECONDS;
    let arrivals = Arrivals::new(squads, content, map);
    let mut plans: SecondaryMap<SquadId, Plan<'_>> = SecondaryMap::new();
    for (id, squad) in squads.iter() {
        let unit = content.unit(squad.unit);
        let aim = match (squad.order, arrivals.slot(id)) {
            (SquadOrder::MoveTo { .. }, Some(&slot)) => Aim::MoveTo {
                slot,
                field: key_of(squad, content, map).and_then(|k| fields.get(&k)),
            },
            _ => Aim::Hold,
        };
        let plan = Plan {
            unit,
            class: content.class(unit.movement),
            escape: fields.escape(unit.movement),
            aim,
        };
        plans.insert(id, plan);
    }

    let ahead = steering.lookahead;
    let slowed = content.combat().suppression.speed;
    for (_, agent) in agents.iter_mut() {
        let plan = &plans[agent.squad];
        let want = wanted(agent.pos, plan, map, ahead, steering.wade_speed);
        // Suppression slows a soldier down.
        let want = want * (1.0 - slowed * agent.suppression);
        turn(agent, want, max_turn);
    }
}

/// The velocity an agent at `pos` wants, before turning.
fn wanted(pos: Vec2, plan: &Plan<'_>, map: &Map, lookahead: u32, wade_speed: Scalar) -> Vec2 {
    let Some(cell) = map.cell_at(pos) else {
        return Vec2::ZERO;
    };
    let Some(cost) = plan.class.cost(map.ground().get(cell).kind()) else {
        let speed = plan.unit.speed.min(wade_speed);
        return direction_vector(plan.escape.direction(cell)) * speed;
    };
    let speed = plan.unit.speed / cost;
    let Aim::MoveTo { slot, field } = plan.aim else {
        return Vec2::ZERO;
    };
    let offset = slot.point - pos;
    let distance = offset.length();
    if distance <= slot.radius {
        return offset * (speed / slot.radius.max(1e-3));
    }
    let inside = (pos - slot.target).length() <= slot.formation + slot.radius;
    if inside && clear(map, plan.class, pos, slot.point) {
        return offset * (speed / distance);
    }
    let Some(field) = field else {
        return Vec2::ZERO;
    };
    let aim = match field.direction(cell) {
        GOAL => slot.target,
        d if usize::from(d) < DIRECTIONS.len() => ahead(field, cell, lookahead, slot.target, map),
        _ => return Vec2::ZERO, // no route
    };
    (aim - pos).normalize_or_zero() * speed
}

/// The point `steps` cells ahead along the field (the target itself once that's the goal).
fn ahead(field: &FlowField, from: Cell, steps: u32, to: Vec2, map: &Map) -> Vec2 {
    let mut cell = from;
    for _ in 0..steps {
        match field.next(cell) {
            Some(next) if next == field.goal() => return to,
            Some(next) => cell = next,
            None => break,
        }
    }
    map.cell_center(cell)
}

/// The unit vector of a field or escape direction; zero for anything else.
#[allow(clippy::cast_precision_loss)] // -1, 0 or 1
fn direction_vector(d: u8) -> Vec2 {
    DIRECTIONS
        .get(usize::from(d))
        .map_or(Vec2::ZERO, |&(dx, dy)| {
            vec2(dx as Scalar, dy as Scalar).normalize_or_zero()
        })
}

/// Turns the heading toward `want` by at most `max_turn`, and moves along the heading:
/// at full speed when facing `want`, not at all when facing away.
fn turn(agent: &mut Agent, want: Vec2, max_turn: Scalar) {
    let speed = want.length();
    if speed < 1e-6 {
        agent.desired = Vec2::ZERO;
        return;
    }
    let diff = angle_diff(agent.heading, want.angle());
    agent.heading = wrap_angle(agent.heading + diff.clamp(-max_turn, max_turn));
    let facing = Vec2::from_angle(agent.heading);
    let along = facing.dot(want / speed).max(0.0);
    agent.desired = facing * (speed * along);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::math::{PI, vec2};
    use crate::forces::Side;
    use crate::testing::{TestMap, TestWorld, at};

    fn desired_after(w: &mut crate::world::World, ticks: u32) -> Vec2 {
        for _ in 0..ticks {
            steer(
                &mut w.forces.agents,
                &w.forces.squads,
                &w.flow_fields,
                &w.map,
                &w.content,
            );
        }
        w.forces.agents.iter().next().unwrap().1.desired
    }

    #[test]
    fn speed_follows_the_ground_cost() {
        // A foot soldier facing east, ordered east, on road and in forest.
        let map = TestMap::rows(&["======================", "TTTTTTTTTTTTTTTTTTTTTT"]);
        let to = SquadOrder::MoveTo { to: at(43.0, 1.0) };
        let mut road = TestWorld::new()
            .map(map)
            .squad("soldier", Side::Attacker, to, &[at(3.0, 1.0)])
            .build();
        let speed = desired_after(&mut road, 1).length();
        assert!((speed - 2.0).abs() < 1e-3, "{speed}");

        let to = SquadOrder::MoveTo { to: at(43.0, 3.0) };
        let mut forest = TestWorld::new()
            .map(TestMap::rows(&[
                "TTTTTTTTTTTTTTTTTTTTTT",
                "TTTTTTTTTTTTTTTTTTTTTT",
            ]))
            .squad("soldier", Side::Attacker, to, &[at(3.0, 3.0)])
            .build();
        let speed = desired_after(&mut forest, 1).length();
        assert!((speed - 2.0 / 1.4).abs() < 1e-3, "{speed}");
    }

    #[test]
    fn heading_turns_at_the_limited_rate() {
        // Facing east (heading 0), ordered west: a half turn at 4 rad/s takes ~0.8 s.
        let to = SquadOrder::MoveTo { to: at(2.0, 25.0) };
        let mut w = TestWorld::new()
            .squad("soldier", Side::Attacker, to, &[at(40.0, 25.0)])
            .build();
        desired_after(&mut w, 1);
        let heading = w.forces.agents.iter().next().unwrap().1.heading;
        let step = w.content.steering().turn_rate * TICK_SECONDS;
        assert!(angle_diff(0.0, heading).abs() - step < 1e-5, "{heading}");
        desired_after(&mut w, 20);
        let heading = w.forces.agents.iter().next().unwrap().1.heading;
        assert!(angle_diff(heading, PI).abs() < 1e-3, "{heading}");
    }

    #[test]
    fn holding_agents_want_nothing() {
        let mut w = TestWorld::new()
            .squad(
                "soldier",
                Side::Defender,
                SquadOrder::Hold,
                &[at(10.0, 10.0)],
            )
            .build();
        assert_eq!(desired_after(&mut w, 3), Vec2::ZERO);
    }

    #[test]
    fn stranded_agents_wade_to_the_nearest_bank() {
        // A soldier in the river, one cell from the west bank.
        let mut w = TestWorld::new()
            .map(TestMap::rows(&["..~~~~..", "..~~~~..", "..~~~~.."]))
            .squad("soldier", Side::Defender, SquadOrder::Hold, &[at(5.0, 3.0)])
            .build();
        // Face west already, so turning doesn't slow it.
        for (_, a) in w.forces.agents.iter_mut() {
            a.heading = PI;
        }
        let want = desired_after(&mut w, 1);
        let wade = w.content.steering().wade_speed;
        assert!((want - vec2(-wade, 0.0)).length() < 1e-4, "{want:?}");
    }
}
