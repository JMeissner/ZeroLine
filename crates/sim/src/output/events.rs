//! Presentation events: what the client is told happened this tick. JSON, tagged by `kind`.

use serde::Serialize;

use crate::ai::Report;
use crate::core::events::{Blast, Cause};
use crate::core::ids::DestructibleId;
use crate::core::math::{Scalar, Vec2};
use crate::forces::{Side, SquadRef};
use crate::mission::MissionResult;
use crate::orders::Command;
use crate::setup::Defense;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum PresentationEvent {
    /// A command that couldn't be applied, and why (`"no such squad"`).
    CommandRejected { reason: String, command: Command },
    /// A command of the enemy commander's that couldn't be applied: a bug in its doctrine.
    /// The client logs it in dev and otherwise ignores it.
    CommanderRejected { reason: String, command: Command },
    /// A bridge or building was destroyed.
    Demolished { target: DestructibleId },
    /// A soldier of `side` fired at the soldier at `to`. Sent whether or not the viewer
    /// sees the shooter: muzzle flashes are seen and heard.
    Shot {
        from: Vec2,
        to: Vec2,
        /// Index into the catalog's weapons.
        weapon: u16,
        side: Side,
        hit: bool,
    },
    /// A soldier of `side` (`unit` is an index into the catalog's units) died at `at`, by
    /// a shot or a blast, facing `heading` (rad: where a wreck points).
    Killed {
        at: Vec2,
        heading: Scalar,
        unit: u16,
        side: Side,
        by: Cause,
    },
    /// A soldier of `side` at `from` fired at an aircraft over `to` (plan M18). Sent to
    /// every view: AA fire is seen from far.
    AirShot {
        from: Vec2,
        to: Vec2,
        /// Index into the catalog's weapons.
        weapon: u16,
        side: Side,
        hit: bool,
    },
    /// An aircraft of `side` (`aircraft`: an index into the catalog's aircraft) was shot
    /// down over `at` by `by`'s `weapon` (an index into the catalog's weapons). It falls
    /// for `air.fall` seconds, then crashes.
    AircraftDowned {
        at: Vec2,
        aircraft: u16,
        side: Side,
        by: Side,
        weapon: u16,
    },
    /// `by` first tracked an aircraft of `side`'s strike (plan M19): where it was, heading
    /// `heading` (rad: where it flies), and its kind (`aircraft`: an index into the catalog's
    /// aircraft). Once per strike. Sent to `by`.
    AircraftSpotted {
        at: Vec2,
        heading: Scalar,
        aircraft: u16,
        side: Side,
        by: Side,
    },
    /// A downed aircraft hit the ground at `at`, heading `heading` (rad: where its wreck
    /// points).
    AircraftCrashed {
        at: Vec2,
        heading: Scalar,
        aircraft: u16,
        side: Side,
    },
    /// A blast of `radius` m at `at`, and where it came from.
    Explosion {
        at: Vec2,
        radius: Scalar,
        from: Blast,
    },
    /// A blast ran along a trench from `from` to `to` (m): one straight stretch of it.
    Channel { from: Vec2, to: Vec2 },
    /// A squad's last soldier died, at `at`. `unit` is an index into the catalog's units.
    SquadDestroyed {
        squad: SquadRef,
        side: Side,
        unit: u16,
        at: Vec2,
    },
    /// A squad broke and runs for a rally point, from `at` (its centroid).
    SquadBroke {
        squad: SquadRef,
        side: Side,
        unit: u16,
        at: Vec2,
    },
    /// A squad that was falling back or routed goes back to its order.
    SquadRallied { squad: SquadRef, side: Side },
    /// A squad settled into a building.
    Garrisoned {
        squad: SquadRef,
        side: Side,
        building: DestructibleId,
    },
    /// A squad is on the ground at `at` out of the air and takes orders: let out of its
    /// helicopter, or down by parachute (plan M22). Sent to its side.
    SquadLanded {
        squad: SquadRef,
        side: Side,
        unit: u16,
        at: Vec2,
    },
    /// A squad bought during the assault appeared at `at` (plan M24), and is on its way. Sent
    /// to its side, and the other if it sees `at`.
    SquadRecruited {
        squad: SquadRef,
        side: Side,
        unit: u16,
        at: Vec2,
    },
    /// `side`'s helicopter found no squad at its pickup, `at`, and turned back (plan M22).
    /// Sent to that side.
    LiftMissed { side: Side, at: Vec2 },
    /// Paratroopers of `side` jumped from a plane over `from` at the area round `at`: each
    /// comes down on one of `points`, `seconds` from now (plan M22). Sent to its side, and the
    /// other if it sees `at`.
    Jumped {
        side: Side,
        from: Vec2,
        at: Vec2,
        points: Vec<Vec2>,
        seconds: Scalar,
    },
    /// The player started the assault: the attack is coming.
    AssaultStarted,
    /// A squad was sold back in prep.
    SquadWithdrawn { squad: SquadRef },
    /// `by` took the sector (an index into the map's sectors). Sent to both sides.
    SectorTaken { sector: u16, by: Side },
    /// Wave `wave` (counted from 0) of the attack arrived. Sent to both sides.
    WaveArrived { wave: u16 },
    /// The enemy commander's radio chatter (plan M8, Decision 8). Sent to both sides.
    Intel { report: Report },
    /// `side` called in `ability` (an index into the catalog's abilities) at `at` (the
    /// point, or the line's middle). Sent to both sides: every strike is telegraphed.
    StrikeCalled { side: Side, ability: u16, at: Vec2 },
    /// `side`'s engineers finished wiring `bridge`: it can be blown. Sent to that side.
    Wired { bridge: DestructibleId, side: Side },
    /// The player's defense when the assault started, in the setup's format (a retry
    /// places it again). Sent to the player's side.
    Defense { defense: Defense },
    /// The battle is over: how it ended and how it went. Sent to everyone, once.
    MissionResolved { result: Box<MissionResult> },
}
