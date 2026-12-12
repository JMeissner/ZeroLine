//! Steering: each agent's `heading` and `desired` velocity, from its squad's destination
//! (`behavior::destination`), its stance, its suppression, the flow field, its unit's speed
//! and the ground it stands on.
//!
//! - Seated, it walks to its seat in the building (pinned: it keeps still).
//! - On ground its class can't enter (a blown bridge, a building it just left), it wades
//!   toward the nearest cell it can, whatever its squad does.
//! - Routed, it runs along its rally field at `rout.speed` × its speed, ignoring
//!   suppression and pinning: panic beats huddling.
//! - Pinned, it wants nothing.
//! - Posted, it walks to its post and eases to a stop there.
//! - Otherwise it follows its squad: nowhere if the squad is stopped; along the field to a
//!   building's nearest door; along the field to its zone, then straight to its own slot in
//!   its squad's share once near with a clear line; or a few cells ahead along the field
//!   toward its squad's slot (`Arrivals`), straight to the slot once inside the formation
//!   with a clear line, slowing linearly to a stop within the slot's radius.
//!
//! Out of contact a soldier steers only every few ticks (`Cadence`), and keeps his velocity
//! in between. Suppression slows it. Its heading turns toward what it wants at its movement class's
//! rate, and it moves along its heading, slower the further that is from where it wants to
//! go. Wanting less than its class's `hold_speed` (easing into a slot), it keeps its heading
//! and creeps straight there, so a vehicle doesn't pivot at every small correction.

use slotmap::SecondaryMap;

use crate::behavior::arrival::{Arrivals, Share, Slot, clear};
use crate::behavior::cadence::Cadence;
use crate::behavior::destination::{Destination, destination};
use crate::behavior::stances::{Stance, Stances};
use crate::content::{Content, MovementClass, Unit};
use crate::core::clock::TICK_SECONDS;
use crate::core::grid::Cell;
use crate::core::ids::SquadId;
use crate::core::math::{Scalar, Vec2, angle_diff, vec2, wrap_angle};
use crate::forces::{Agent, Agents, PerSide, Squad, SquadOrder, Squads};
use crate::map::Map;
use crate::movement::Goal;
use crate::movement::escape::Escape;
use crate::movement::flow_field::{DIRECTIONS, GOAL};
use crate::movement::flow_fields::{FlowFields, key_of};
use crate::movement::route::RouteView;
use crate::zones::{self, Zones};

/// Within this distance of its post a soldier slows to a stop, m.
const POST_EASE: Scalar = 1.0;
/// Within this distance of its seat's center, m.
const SEAT_EASE: Scalar = 0.5;
/// How near its share a soldier walks straight to his slot (with a clear line), m.
const SHARE_REACH: Scalar = 10.0;
/// A gun turned this close to the way it faces stays as it is, rad.
const FACED: Scalar = 1e-4;

/// What a squad's agents steer by this tick.
struct Plan<'a> {
    unit: &'a Unit,
    class: &'a MovementClass,
    escape: &'a Escape,
    routed: bool,
    gun: Gun,
    aim: Aim<'a>,
}

enum Aim<'a> {
    /// Stopped (or nowhere to go).
    Stand,
    /// Toward a point, and its slot there. `field` is `None` only if the cache doesn't have
    /// it yet.
    Slot {
        slot: Slot,
        field: Option<RouteView<'a>>,
    },
    /// Toward the nearest door of a building.
    Door { field: Option<RouteView<'a>> },
    /// Toward the zone, then each soldier to his own slot in the squad's share.
    Zone {
        share: &'a Share,
        field: Option<RouteView<'a>>,
    },
}

/// What every agent's steering reads.
struct Ground<'a> {
    map: &'a Map,
    content: &'a Content,
}

#[allow(clippy::too_many_arguments)] // the stores steering reads, spelled out (architecture §3)
pub fn steer(
    agents: &mut Agents,
    squads: &Squads,
    stances: &Stances,
    fields: &FlowFields,
    map: &Map,
    content: &Content,
    home: &PerSide<Vec2>,
    zones: &Zones,
    arrivals: &Arrivals,
    cadence: &Cadence,
) {
    let mut plans: SecondaryMap<SquadId, Plan<'_>> = SecondaryMap::new();
    for (id, squad) in squads.iter() {
        let unit = content.unit(squad.unit);
        let field = || key_of(squad, home, zones, content, map).and_then(|k| fields.get(&k));
        let aim = match destination(squad, home, zones, map, content) {
            None => Aim::Stand,
            Some(Destination {
                goal: Goal::Building(_),
                ..
            }) => Aim::Door { field: field() },
            Some(Destination {
                goal: Goal::Zone(_),
                ..
            }) => match arrivals.share(id) {
                Some(share) => Aim::Zone {
                    share,
                    field: field(),
                },
                None => Aim::Stand,
            },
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
            gun: gun(squad, unit),
            aim,
        };
        plans.insert(id, plan);
    }

    let g = Ground { map, content };
    // Each soldier's index in his squad, in store order (his slot in a zone).
    let mut index: SecondaryMap<SquadId, usize> = SecondaryMap::new();
    for (id, agent) in agents.iter_mut() {
        let k = index.entry(agent.squad).map_or(0, |e| {
            let k = e.or_insert(0);
            *k += 1;
            *k - 1
        });
        if !cadence.due(id, agent.squad) {
            continue;
        }
        let plan = &plans[agent.squad];
        if let Gun::Planted { faces } = plan.gun {
            swing(agent, faces, plan.class, cadence.ticks(agent.squad));
            continue;
        }
        let want = wanted(agent, k, stances.get(id), plan, &g);
        turn(agent, want, plan.class, cadence.ticks(agent.squad));
    }
}

/// Whether a squad is a gun standing on its point.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Gun {
    /// It walks or drives, or is a gun still being towed.
    No,
    /// It stands there for good, facing `faces` (rad).
    Planted { faces: Scalar },
}

fn gun(squad: &Squad, unit: &Unit) -> Gun {
    match squad.order {
        SquadOrder::Emplaced { at, toward } if squad.planted(unit) => Gun::Planted {
            faces: (toward - at).angle(),
        },
        _ => Gun::No,
    }
}

/// A planted gun stands still and turns to the way it faces (it already does, unless it was
/// just towed in).
#[allow(clippy::cast_precision_loss)] // a few ticks
fn swing(agent: &mut Agent, faces: Scalar, class: &MovementClass, ticks: u32) {
    agent.desired = Vec2::ZERO;
    let off = angle_diff(agent.heading, faces);
    if off.abs() > FACED {
        let most = class.turn_rate * TICK_SECONDS * ticks as Scalar;
        agent.heading = wrap_angle(agent.heading + off.clamp(-most, most));
    }
}

/// The velocity an agent (the `k`-th of his squad) wants, before turning.
fn wanted(agent: &Agent, k: usize, stance: Stance, plan: &Plan<'_>, g: &Ground<'_>) -> Vec2 {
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
        return toward(pos, cell, k, plan, run, map, steering.lookahead);
    }
    if pinned {
        return Vec2::ZERO;
    }
    let want = match stance {
        Stance::Posted { post } => ease(post - pos, speed, POST_EASE),
        _ => toward(pos, cell, k, plan, speed, map, steering.lookahead),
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

/// Following the squad: to its slot, to a building's door, or to the `k`-th soldier's slot
/// in the squad's share of its zone.
fn toward(
    pos: Vec2,
    cell: Cell,
    k: usize,
    plan: &Plan<'_>,
    speed: Scalar,
    map: &Map,
    lookahead: u32,
) -> Vec2 {
    match plan.aim {
        Aim::Zone { share, field } => {
            let Some(slot) = share.slot(k) else {
                return Vec2::ZERO;
            };
            let offset = slot - pos;
            let distance = offset.length();
            if distance <= POST_EASE {
                return offset * (speed / POST_EASE);
            }
            let (min, max) = zones::bounds(share.area, map.cell_size());
            let near = pos.x >= min.x - SHARE_REACH
                && pos.x <= max.x + SHARE_REACH
                && pos.y >= min.y - SHARE_REACH
                && pos.y <= max.y + SHARE_REACH;
            if near && clear(map, plan.class, pos, slot) {
                return offset * (speed / distance);
            }
            let Some(field) = field else {
                return Vec2::ZERO;
            };
            let aim = match field.direction(cell) {
                GOAL => slot,
                d if usize::from(d) < DIRECTIONS.len() => {
                    ahead(field, cell, lookahead, Some(slot), map)
                }
                _ => return Vec2::ZERO, // no route
            };
            (aim - pos).normalize_or_zero() * speed
        }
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
fn ahead(field: RouteView<'_>, from: Cell, steps: u32, to: Option<Vec2>, map: &Map) -> Vec2 {
    match field.ahead(from, steps) {
        (cell, true) => to.unwrap_or_else(|| map.cell_center(cell)),
        (cell, false) => map.cell_center(cell),
    }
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

/// Turns the heading toward `want` by at most the class's turn in `ticks` ticks (the ticks
/// until it steers again), and moves along the heading: at full speed when facing `want`,
/// not at all when facing away. Below the class's `hold_speed` it keeps its heading and
/// moves along `want` itself.
#[allow(clippy::cast_precision_loss)] // a few ticks
fn turn(agent: &mut Agent, want: Vec2, class: &MovementClass, ticks: u32) {
    let speed = want.length();
    if speed < 1e-6 {
        agent.desired = Vec2::ZERO;
        return;
    }
    if speed < class.hold_speed {
        agent.desired = want;
        return;
    }
    let max_turn = class.turn_rate * TICK_SECONDS * ticks as Scalar;
    let diff = angle_diff(agent.heading, want.angle());
    agent.heading = wrap_angle(agent.heading + diff.clamp(-max_turn, max_turn));
    let facing = Vec2::from_angle(agent.heading);
    let along = facing.dot(want / speed).max(0.0);
    agent.desired = facing * (speed * along);
}

#[cfg(test)]
mod tests;
