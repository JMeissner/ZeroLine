//! Steering: each agent's `heading` and `desired` velocity, from its squad's destination
//! (`behavior::destination`), its stance, its suppression, the flow field, its unit's speed
//! and the ground it stands on.
//!
//! - Seated, it walks to its seat in the building (pinned: it keeps still).
//! - On ground its class can't enter (a blown bridge, a building it just left), it wades
//!   toward the nearest cell it can, whatever its squad does.
//! - Routed, it runs along the rally field at `rout.speed` × its speed, ignoring
//!   suppression and pinning: panic beats huddling.
//! - Pinned, it wants nothing.
//! - Posted, it walks to its post and eases to a stop there.
//! - Otherwise it follows its squad: nowhere if the squad is stopped; along the field to a
//!   building's nearest door; or a few cells ahead along the field toward its squad's slot
//!   (`Arrivals`), straight to the slot once inside the formation with a clear line,
//!   slowing linearly to a stop within the slot's radius.
//!
//! Suppression slows it. Its heading turns toward what it wants at a limited rate, and it
//! moves along its heading, slower the further that is from where it wants to go.

use slotmap::SecondaryMap;

use crate::behavior::arrival::{Arrivals, Slot, clear};
use crate::behavior::destination::{Destination, destination};
use crate::behavior::stances::{Stance, Stances};
use crate::content::{Content, MovementClass, Unit};
use crate::core::clock::TICK_SECONDS;
use crate::core::grid::Cell;
use crate::core::ids::SquadId;
use crate::core::math::{Scalar, Vec2, angle_diff, vec2, wrap_angle};
use crate::forces::{Agent, Agents, PerSide, Squads};
use crate::map::Map;
use crate::movement::Goal;
use crate::movement::escape::Escape;
use crate::movement::flow_field::{DIRECTIONS, FlowField, GOAL};
use crate::movement::flow_fields::{FlowFields, key_of};

/// Within this distance of its post a soldier slows to a stop, m.
const POST_EASE: Scalar = 1.0;
/// Within this distance of its seat's center, m.
const SEAT_EASE: Scalar = 0.5;

/// What a squad's agents steer by this tick.
struct Plan<'a> {
    unit: &'a Unit,
    class: &'a MovementClass,
    escape: &'a Escape,
    routed: bool,
    aim: Aim<'a>,
}

enum Aim<'a> {
    /// Stopped (or nowhere to go).
    Stand,
    /// Toward a point, and its slot there. `field` is `None` only if the cache doesn't have
    /// it yet.
    Slot {
        slot: Slot,
        field: Option<&'a FlowField>,
    },
    /// Toward the nearest door of a building.
    Door { field: Option<&'a FlowField> },
}

/// What every agent's steering reads.
struct Ground<'a> {
    map: &'a Map,
    content: &'a Content,
}

pub fn steer(
    agents: &mut Agents,
    squads: &Squads,
    stances: &Stances,
    fields: &FlowFields,
    map: &Map,
    content: &Content,
    rally: &PerSide<Vec2>,
) {
    let max_turn = content.steering().turn_rate * TICK_SECONDS;
    let arrivals = Arrivals::new(squads, rally, content, map);
    let mut plans: SecondaryMap<SquadId, Plan<'_>> = SecondaryMap::new();
    for (id, squad) in squads.iter() {
        let unit = content.unit(squad.unit);
        let field = || key_of(squad, rally, content, map).and_then(|k| fields.get(&k));
        let aim = match destination(squad, rally, map) {
            None => Aim::Stand,
            Some(Destination {
                goal: Goal::Building(_),
                ..
            }) => Aim::Door { field: field() },
            Some(_) => match arrivals.slot(id) {
                Some(&slot) => Aim::Slot {
                    slot,
                    field: field(),
                },
                None => Aim::Stand,
            },
        };
        let plan = Plan {
            unit,
            class: content.class(unit.movement),
            escape: fields.escape(unit.movement),
            routed: squad.state.routed(),
            aim,
        };
        plans.insert(id, plan);
    }

    let g = Ground { map, content };
    for (id, agent) in agents.iter_mut() {
        let want = wanted(agent, stances.get(id), &plans[agent.squad], &g);
        turn(agent, want, max_turn);
    }
}

/// The velocity an agent wants, before turning.
fn wanted(agent: &Agent, stance: Stance, plan: &Plan<'_>, g: &Ground<'_>) -> Vec2 {
    let (map, pos) = (g.map, agent.pos);
    let Some(cell) = map.cell_at(pos) else {
        return Vec2::ZERO;
    };
    let rules = g.content.combat();
    let pinned = rules.pinned(agent.suppression);
    if let Stance::Seated { building, seat } = stance {
        let Some(&seat) = map.seats(building).get(usize::from(seat)) else {
            return Vec2::ZERO;
        };
        return if pinned {
            Vec2::ZERO
        } else {
            ease(map.cell_center(seat) - pos, plan.unit.speed, SEAT_EASE)
        };
    }
    let steering = g.content.steering();
    let Some(cost) = plan.class.cost(map.ground().get(cell).kind()) else {
        let speed = plan.unit.speed.min(steering.wade_speed);
        return direction_vector(plan.escape.direction(cell)) * speed;
    };
    let speed = plan.unit.speed / cost;
    if plan.routed {
        let run = speed * g.content.behavior().rout_speed;
        return toward(pos, cell, plan, run, map, steering.lookahead);
    }
    if pinned {
        return Vec2::ZERO;
    }
    let want = match stance {
        Stance::Posted { post } => ease(post - pos, speed, POST_EASE),
        _ => toward(pos, cell, plan, speed, map, steering.lookahead),
    };
    want * (1.0 - rules.suppression.speed * agent.suppression)
}

/// `speed` toward `offset`, slowing linearly to a stop within `radius` of it.
fn ease(offset: Vec2, speed: Scalar, radius: Scalar) -> Vec2 {
    let distance = offset.length();
    if distance <= radius {
        offset * (speed / radius)
    } else {
        offset * (speed / distance)
    }
}

/// Following the squad: to its slot, or to a building's door.
fn toward(
    pos: Vec2,
    cell: Cell,
    plan: &Plan<'_>,
    speed: Scalar,
    map: &Map,
    lookahead: u32,
) -> Vec2 {
    match plan.aim {
        Aim::Stand => Vec2::ZERO,
        Aim::Door { field } => {
            let Some(field) = field else {
                return Vec2::ZERO;
            };
            if usize::from(field.direction(cell)) >= DIRECTIONS.len() {
                return Vec2::ZERO; // at a door, or no route
            }
            (ahead(field, cell, lookahead, None, map) - pos).normalize_or_zero() * speed
        }
        Aim::Slot { slot, field } => {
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
                d if usize::from(d) < DIRECTIONS.len() => {
                    ahead(field, cell, lookahead, Some(slot.target), map)
                }
                _ => return Vec2::ZERO, // no route
            };
            (aim - pos).normalize_or_zero() * speed
        }
    }
}

/// The point `steps` cells ahead along the field: `to` (or the goal cell's center) once
/// that's the goal.
fn ahead(field: &FlowField, from: Cell, steps: u32, to: Option<Vec2>, map: &Map) -> Vec2 {
    let mut cell = from;
    for _ in 0..steps {
        match field.next(cell) {
            Some(next) if field.direction(next) == GOAL => {
                return to.unwrap_or_else(|| map.cell_center(next));
            }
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
mod tests;
