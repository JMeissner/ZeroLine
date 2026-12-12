//! Typed event queues: one system pushes, later systems in the pipeline read,
//! and the queue is cleared at the end of the tick. Not callbacks: nothing runs
//! "somewhere else" when an event is pushed.
//!
//! The simulation's internal event types live here too; presentation events (what the
//! client is told) are in `output::events`.

use serde::Serialize;

use crate::abilities::Aimed;
use crate::core::clock::Duration;
use crate::core::grid::CellRect;
use crate::core::ids::{
    AbilityDefId, AgentId, AircraftId, DestructibleId, SquadId, StructureDefId, StructureId,
    UnitDefId, WeaponDefId,
};
use crate::core::math::{Scalar, Vec2};
use crate::forces::{Rider, Side, SquadOrder};
use crate::map::Footprint;

/// The player started the assault. Applied by `mission::start_assault`, the only writer of
/// the phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartAssault;

/// A squad was bought: `forces::deploy` spawns it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deploy {
    pub unit: UnitDefId,
    pub side: Side,
    pub order: SquadOrder,
    pub from: Spawn,
}

/// Where a bought squad appears.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spawn {
    /// Where its order sends it (prep): on its slots in a zone, or at a building's door.
    OnTarget,
    /// Around `at`, its side's base, facing `faces`: it walks to its order's target.
    At { at: Vec2, faces: Vec2 },
}

/// A soldier of `side` fired from `at` (`combat::fire`). `vision::flash` shows his spot to
/// the other side: muzzle flashes give a shooter away, even one hidden in a wood.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fired {
    pub side: Side,
    pub at: Vec2,
}

/// A squad was sold back (or its zone erased in prep). `forces::despawn_dead` removes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Withdraw {
    pub squad: SquadId,
}

/// A structure was bought in prep, or laid out for engineers during the assault.
/// `map::build` places it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Build {
    pub def: StructureDefId,
    pub side: Side,
    pub footprint: Footprint,
    pub start: StructureStart,
}

/// How a structure starts out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StructureStart {
    /// Standing at once (bought in prep).
    Placed,
    /// A site with nothing built yet, for engineers to build.
    Site,
}

/// Engineers put `ticks` soldier-ticks of work into a site this tick (`construction::work`).
/// `map::build` adds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Work {
    pub site: StructureId,
    pub ticks: u32,
}

/// A structure is gone: sold back (`orders`), or flattened by a vehicle (`map::crush`).
/// `map::build` removes it.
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
    pub source: Cause,
    pub damage: Scalar,
    pub suppression: Scalar,
}

/// What caused a hit, and so a death: a shot, or a blast. `Killed` carries it, so the
/// harness's ledger can credit each kill.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum Cause {
    /// A shot from this weapon (an index into the catalog's weapons).
    Weapon {
        weapon: u16,
    },
    Blast {
        from: Blast,
    },
}

/// Where a blast hits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BlastArea {
    /// Everyone within `radius` m of `at`: a shell, a bomb, a mine.
    Circle { at: Vec2, radius: Scalar },
    /// Everyone inside the rectangle (m): a bridge or building blown, grown by the
    /// demolition margin.
    Rect { min: Vec2, max: Vec2 },
}

impl BlastArea {
    /// Its middle, and the radius of the circle around it (how the client shows it).
    pub fn circle(self) -> (Vec2, Scalar) {
        match self {
            BlastArea::Circle { at, radius } => (at, radius),
            BlastArea::Rect { min, max } => ((min + max) * 0.5, (max - min).length() * 0.5),
        }
    }

    /// Whether it reaches into the rectangle from `min` to `max` (m).
    pub fn touches(self, min: Vec2, max: Vec2) -> bool {
        match self {
            BlastArea::Circle { at, radius } => {
                let nearest = Vec2 {
                    x: at.x.clamp(min.x, max.x),
                    y: at.y.clamp(min.y, max.y),
                };
                (nearest - at).length_squared() <= radius * radius
            }
            BlastArea::Rect { min: a, max: b } => {
                a.x <= max.x && min.x <= b.x && a.y <= max.y && min.y <= b.y
            }
        }
    }

    /// Whether `p` is in it.
    pub fn contains(self, p: Vec2) -> bool {
        match self {
            BlastArea::Circle { at, radius } => (p - at).length_squared() <= radius * radius,
            BlastArea::Rect { min, max } => {
                p.x >= min.x && p.x <= max.x && p.y >= min.y && p.y <= max.y
            }
        }
    }
}

/// Where a blast came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum Blast {
    /// An impact of this ability (an index into the catalog's abilities), called by `side`.
    Ability { ability: u16, side: Side },
    /// A mine of this structure (an index into the catalog's structures) went off.
    Mine { structure: u16 },
    /// A bridge or building blown.
    Demolition,
    /// The shell of this weapon (an index into the catalog's weapons), fired by `side`.
    Weapon { weapon: u16, side: Side },
    /// An aircraft of this kind (an index into the catalog's aircraft), flown by `side`,
    /// crashed (plan M18).
    Crash { aircraft: u16, side: Side },
}

/// An agent's health reached zero this tick. `forces::despawn_dead` removes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Death {
    pub agent: AgentId,
    pub squad: SquadId,
    pub at: Vec2,
    pub source: Cause,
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

/// A side called in an ability (checked and paid for by `orders`, which picked the asset).
/// `abilities::run` starts the strike and sets the reload.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cast {
    pub side: Side,
    pub ability: AbilityDefId,
    pub target: Aimed,
    /// Where the reload goes: the side's cooldown, or the asset that fired.
    pub reload: crate::abilities::Reload,
    /// Where the strike comes from.
    pub origin: crate::abilities::Origin,
}

/// A strike with a carrier started this tick: `air::fly` launches its aircraft (plan M18).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Launch {
    pub strike: crate::core::ids::StrikeId,
}

/// A lift's squad boards `aircraft` this tick (`abilities::run`, plan M22): `forces::embark`
/// takes its soldiers off the map at the end of the tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Embark {
    pub squad: SquadId,
    pub aircraft: AircraftId,
}

/// A squad's soldiers are off the map (`forces::embark`): `air::load` puts them aboard.
#[derive(Clone, Debug, PartialEq)]
pub struct Boarded {
    pub squad: SquadId,
    pub aircraft: AircraftId,
    pub riders: Vec<Rider>,
}

/// What a strike asks of its helicopter this tick (`abilities::run`), for `air::fly`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Handling {
    /// Its squad isn't at the pickup: fly home.
    Recall { aircraft: AircraftId },
    /// Let the squad aboard out at `at`.
    SetDown { aircraft: AircraftId, at: Vec2 },
}

/// Soldiers who come out of the air this tick, for `forces::land` (plan M22).
#[derive(Clone, Debug, PartialEq)]
pub enum Landing {
    /// A helicopter lets `squad` out at `at` (`air::fly`).
    SetDown {
        squad: SquadId,
        riders: Vec<Rider>,
        at: Vec2,
    },
    /// A helicopter crashed with `squad` aboard (`air::fly`): all are lost.
    Lost {
        squad: SquadId,
        riders: Vec<Rider>,
        at: Vec2,
        heading: Scalar,
        /// What killed them.
        crash: Blast,
    },
    /// A squad of `unit` (unless the mission names another) jumps from a plane over `from`
    /// (`abilities::run`), and lands `falls` later within `radius` m of `at`.
    Jump {
        side: Side,
        unit: UnitDefId,
        from: Vec2,
        at: Vec2,
        radius: Scalar,
        falls: Duration,
    },
}

/// A shot at an aircraft (`combat::fire`), for `air::apply_hits`: `damage` 0 on a miss.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirHit {
    pub aircraft: crate::core::ids::AircraftId,
    pub damage: Scalar,
    /// Who fired, with what.
    pub side: Side,
    pub weapon: WeaponDefId,
}

/// A blast: every agent in its area takes one hit (`combat::explode` turns it into `Hit`s),
/// and every building and standing structure it touches loses `structure_damage` hit points
/// (`map::demolish`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Explosion {
    pub area: BlastArea,
    pub damage: Scalar,
    pub suppression: Scalar,
    pub structure_damage: Scalar,
    pub from: Blast,
}

/// A building came down (`map::demolish`): everyone inside its rectangle (m), the soldiers
/// sitting in it, dies. `combat::explode` turns it into `Hit`s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Collapse {
    pub min: Vec2,
    pub max: Vec2,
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
