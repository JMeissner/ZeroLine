//! Typed event queues: one system pushes, later systems in the pipeline read,
//! and the queue is cleared at the end of the tick. Not callbacks: nothing runs
//! "somewhere else" when an event is pushed.
//!
//! The simulation's internal event types live here too; presentation events (what the
//! client is told) are in `output::events`.

use crate::core::grid::CellRect;
use crate::core::ids::{
    AbilityDefId, AgentId, DestructibleId, SquadId, StructureDefId, StructureId, UnitDefId,
};
use crate::core::math::{Scalar, Vec2};
use crate::forces::{Side, SquadOrder};
use crate::orders::Target;

/// The player started the assault. Applied by `mission::start_assault`, the only writer of
/// the phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartAssault;

/// A squad was bought: `forces::deploy` spawns it where its order sends it (on its slots
/// in a zone, or at a building's door).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deploy {
    pub unit: UnitDefId,
    pub side: Side,
    pub order: SquadOrder,
}

/// A squad was sold back (or its zone erased in prep). `forces::despawn_dead` removes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Withdraw {
    pub squad: SquadId,
}

/// A structure was bought. `map::build` places it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Build {
    pub def: StructureDefId,
    pub side: Side,
    pub area: CellRect,
}

/// A structure was sold back. `map::build` removes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clear {
    pub structure: StructureId,
}

/// A mine of this minefield went off (`combat::mines`). `map::build` takes the charge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MineSpent {
    pub structure: StructureId,
}

/// A request to destroy a bridge or building. Applied by `map::demolish`, the only writer
/// of destructible state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Demolish {
    pub target: DestructibleId,
}

/// The ground changed in `area` (a bridge became water, a building rubble). Flow fields
/// whose costs it touches are rebuilt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapChanged {
    pub area: CellRect,
}

/// Something hit an agent. A miss that passes close is a hit for 0 damage: it still
/// suppresses. Applied by `forces::apply_hits`, the only writer of health and suppression.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub target: AgentId,
    pub source: HitSource,
    pub damage: Scalar,
    pub suppression: Scalar,
}

/// What caused a hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitSource {
    /// A shot from this agent.
    Agent(AgentId),
    Explosion,
}

/// An agent's health reached zero this tick. `forces::despawn_dead` removes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Death {
    pub agent: AgentId,
    pub squad: SquadId,
    pub at: Vec2,
    pub source: HitSource,
}

/// A squad broke this tick (pushed by `behavior::update_squads`). `morale::update` shocks
/// its friendly neighbours with it: the cascade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Broke {
    pub squad: SquadId,
    pub side: Side,
    /// Its centroid.
    pub at: Vec2,
}

/// A side called in an ability (checked and paid for by `orders`). `abilities::run` starts
/// the strike and sets the cooldown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cast {
    pub side: Side,
    pub ability: AbilityDefId,
    pub target: Target,
}

/// A blast: every agent within `radius` of `at` takes one hit. `combat::explode` turns it
/// into `Hit`s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Explosion {
    pub at: Vec2,
    pub radius: Scalar,
    pub damage: Scalar,
    pub suppression: Scalar,
}

#[derive(Clone, Debug)]
pub struct EventQueue<T> {
    items: Vec<T>,
}

impl<T> Default for EventQueue<T> {
    fn default() -> Self {
        EventQueue { items: Vec::new() }
    }
}

impl<T> EventQueue<T> {
    pub fn push(&mut self, event: T) {
        self.items.push(event);
    }

    /// The events in the order they were pushed.
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.items.iter()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Removes and returns all events, in push order.
    pub fn drain(&mut self) -> std::vec::Drain<'_, T> {
        self.items.drain(..)
    }

    /// Keeps only the events `keep` is true for (a request taken back in the same tick).
    pub fn retain(&mut self, keep: impl FnMut(&T) -> bool) {
        self.items.retain(keep);
    }

    /// Empties the queue but keeps its memory for the next tick.
    pub fn clear(&mut self) {
        self.items.clear();
    }
}

impl<'a, T> IntoIterator for &'a EventQueue<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_push_order() {
        let mut q = EventQueue::default();
        q.push(3);
        q.push(1);
        q.push(2);
        assert_eq!(q.iter().copied().collect::<Vec<_>>(), [3, 1, 2]);
        assert_eq!(q.len(), 3);
    }

    #[test]
    fn drain_and_clear_empty_it() {
        let mut q = EventQueue::default();
        q.push("a");
        q.push("b");
        assert_eq!(q.drain().collect::<Vec<_>>(), ["a", "b"]);
        assert!(q.is_empty());
        q.push("c");
        q.clear();
        assert!(q.is_empty());
    }
}
