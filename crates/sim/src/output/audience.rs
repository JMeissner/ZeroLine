//! Who may get each presentation event (plan M9, Decision 11), stamped by `collect` from
//! the fog at the end of the tick.
//!
//! | Event | Goes to |
//! |---|---|
//! | `shot`, `explosion`, `demolished`, `sectorTaken`, `waveArrived`, `intel`, `assaultStarted`, `strikeCalled`, `commanderRejected` | everyone |
//! | `killed`, `squadBroke`, `jumped`, `squadRecruited`, `garrisoned` | the soldier's (squad's) side, and the other side if it sees `at` (the building) |
//! | `squadRallied`, `squadDestroyed`, `squadLanded`, `liftMissed`, `wired` | the squad's (wiring) side |
//! | `aircraftSpotted` | the side that spotted it |
//! | `commandRejected`, `squadWithdrawn`, `defense` | the player's side |
//! | `missionResolved` | everyone |

use crate::core::math::Vec2;
use crate::forces::{PerSide, Side};
use crate::map::Map;
use crate::output::{PresentationEvent, View};
use crate::vision::Vision;

/// Which sides may get one event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Audience(PerSide<bool>);

impl Audience {
    pub const EVERYONE: Audience = Audience(PerSide {
        defender: true,
        attacker: true,
    });

    /// Only `side`.
    pub fn only(side: Side) -> Audience {
        let mut sides = PerSide {
            defender: false,
            attacker: false,
        };
        *sides.of_mut(side) = true;
        Audience(sides)
    }

    /// Whether `view` gets it: a side if it's in the audience, `All` always.
    pub fn reaches(self, view: View) -> bool {
        match view {
            View::All => true,
            View::Side { side } => self.0.get(side),
        }
    }
}

/// Who may get `event`.
pub fn of(event: &PresentationEvent, vision: &Vision, map: &Map, player: Side) -> Audience {
    // Its own side, and the other if it sees `at`.
    let seen = |side: Side, at: Vec2| {
        let mut a = Audience::only(side);
        *a.0.of_mut(side.other()) = vision.sees(side.other(), at);
        a
    };
    match event {
        PresentationEvent::Shot { .. }
        | PresentationEvent::AirShot { .. }
        | PresentationEvent::AircraftDowned { .. }
        | PresentationEvent::AircraftCrashed { .. }
        | PresentationEvent::Explosion { .. }
        | PresentationEvent::Channel { .. }
        | PresentationEvent::Demolished { .. }
        | PresentationEvent::SectorTaken { .. }
        | PresentationEvent::WaveArrived { .. }
        | PresentationEvent::Intel { .. }
        | PresentationEvent::AssaultStarted
        | PresentationEvent::StrikeCalled { .. }
        | PresentationEvent::CommanderRejected { .. }
        | PresentationEvent::MissionResolved { .. } => Audience::EVERYONE,
        PresentationEvent::Killed { at, side, .. }
        | PresentationEvent::Jumped { at, side, .. }
        | PresentationEvent::SquadRecruited { at, side, .. }
        | PresentationEvent::SquadBroke { at, side, .. } => seen(*side, *at),
        PresentationEvent::Garrisoned { side, building, .. } => {
            let area = map.destructible(*building).area;
            let at = map
                .cell_center(area.min)
                .lerp(map.cell_center(area.max), 0.5);
            seen(*side, at)
        }
        PresentationEvent::SquadRallied { side, .. }
        | PresentationEvent::SquadDestroyed { side, .. }
        | PresentationEvent::SquadLanded { side, .. }
        | PresentationEvent::LiftMissed { side, .. }
        | PresentationEvent::Wired { side, .. } => Audience::only(*side),
        PresentationEvent::AircraftSpotted { by, .. } => Audience::only(*by),
        PresentationEvent::CommandRejected { .. }
        | PresentationEvent::SquadWithdrawn { .. }
        | PresentationEvent::Defense { .. } => Audience::only(player),
    }
}
