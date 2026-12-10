//! Moves agents: the only writer of agent positions. Also owns the flow-field cache.
//!
//! `move_agents` adds separation to the velocity behavior asked for and moves each agent,
//! but never into a cell its class can't enter: it tries the move, then its x-only and
//! y-only parts, then stays put. An agent already on such ground (a blown bridge, a
//! building it just left) may only move to cells no farther from passable ground. The map
//! edge is impassable too. A soldier seated in a building may also walk on that building's
//! cells, and isn't pushed apart from others. An emplaced gun never moves: others are pushed
//! off it, it isn't pushed.

pub mod chunks;
pub mod costs;
pub mod crossings;
pub mod escape;
#[cfg(test)]
mod field_tests;
pub mod flow_field;
pub mod flow_fields;
pub mod route;
#[cfg(test)]
mod route_tests;
#[cfg(test)]
mod tests;

pub use flow_fields::{FieldKey, FlowFields, Goal};

use crate::behavior::{Stance, Stances};
use crate::content::{Content, MovementClass, SteeringDef};
use crate::core::clock::TICK_SECONDS;
use crate::core::grid::Cell;
use crate::core::ids::{AgentId, DestructibleId};
use crate::core::math::{Scalar, Vec2, vec2};
use crate::core::spatial::SpatialHash;
use crate::forces::{Agents, Squads};
use crate::map::{Ground, Map};
use crate::movement::escape::Escape;

/// Moves every agent by one tick. Neighbors come from `spatial`, which still holds the
/// positions from the start of the tick, so the result doesn't depend on visit order.
pub fn move_agents(
    agents: &mut Agents,
    squads: &Squads,
    stances: &Stances,
    spatial: &SpatialHash,
    fields: &FlowFields,
    map: &Map,
    content: &Content,
) {
    let steering = content.steering();
    let max_radius = content.max_radius();
    for (id, agent) in agents.iter_mut() {
        let squad = squads
            .get(agent.squad)
            .expect("agents belong to live squads");
        let unit = content.unit(squad.unit);
        if unit.mobility.emplaced() {
            agent.prev_pos = agent.pos;
            continue;
        }
        // A fast body pushes as hard as it moves, or an arriving vehicle drives into a crowd.
        let strength = steering.separation_strength.max(unit.speed);
        let inside = match stances.get(id) {
            Stance::Seated { building, .. } => Some(building),
            _ => None,
        };
        let push = if inside.is_some() {
            Vec2::ZERO
        } else {
            separation(
                id,
                agent.pos,
                unit.radius,
                max_radius,
                strength,
                steering,
                spatial,
            )
        };
        let ground = Guard {
            map,
            class: content.class(unit.movement),
            escape: fields.escape(unit.movement),
            inside,
        };
        agent.prev_pos = agent.pos;
        agent.pos = ground.step(agent.pos, (agent.desired + push) * TICK_SECONDS);
        debug_assert!(
            agent.pos.is_finite(),
            "agent {id:?} has a non-finite position"
        );
    }
}

/// Keeps one agent's moves on ground its class can enter.
struct Guard<'a> {
    map: &'a Map,
    class: &'a MovementClass,
    escape: &'a Escape,
    /// The building it's seated in, whose cells it may walk on.
    inside: Option<DestructibleId>,
}

impl Guard<'_> {
    /// `from + delta`, or as much of it as the ground allows.
    fn step(&self, from: Vec2, delta: Vec2) -> Vec2 {
        let here = self.map.cell_at(from);
        [delta, vec2(delta.x, 0.0), vec2(0.0, delta.y)]
            .into_iter()
            .map(|d| from + d)
            .find(|&to| self.allows(here, to))
            .unwrap_or(from)
    }

    fn allows(&self, from: Option<Cell>, to: Vec2) -> bool {
        let Some(cell) = self.map.cell_at(to) else {
            return false;
        };
        let ground = *self.map.ground().get(cell);
        if self.class.passable(ground.kind()) {
            return true;
        }
        if let (Some(b), Ground::Building(here)) = (self.inside, ground) {
            return b == here;
        }
        // Stranded: any cell no farther from passable ground is fine. (Not only closer
        // ones: a diagonal way out would otherwise need the move to hit the exact corner.)
        from.is_some_and(|from| self.escape.distance(cell) <= self.escape.distance(from))
    }
}

/// The push away from overlapping neighbours: each pair keeps `rA + rB + gap` apart, the
/// push falling off linearly from `strength` at the same spot. Capped at that strength, so
/// a dense crowd can't fling an agent.
fn separation(
    id: AgentId,
    pos: Vec2,
    radius: Scalar,
    max_radius: Scalar,
    strength: Scalar,
    steering: &SteeringDef,
    spatial: &SpatialHash,
) -> Vec2 {
    let mut push = Vec2::ZERO;
    if strength <= 0.0 {
        return push;
    }
    let reach = radius + max_radius + steering.separation_gap;
    spatial.for_each_within(pos, reach, |other| {
        if other.id == id {
            return;
        }
        let range = radius + other.radius + steering.separation_gap;
        let away = pos - other.pos;
        let distance = away.length();
        if distance >= range {
            return;
        }
        let direction = if distance > 1e-4 {
            away / distance
        } else {
            // Two agents on the same spot: split them along x, by ID, so it's deterministic.
            if id < other.id {
                vec2(-1.0, 0.0)
            } else {
                vec2(1.0, 0.0)
            }
        };
        push += direction * (strength * (1.0 - distance / range));
    });
    let length = push.length();
    if length > strength {
        push * (strength / length)
    } else {
        push
    }
}
