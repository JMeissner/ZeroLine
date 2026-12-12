//! Soldiers who leave the map for a helicopter (plan M22). Their squad stays in the store with
//! its ref, order, state and morale, and no soldiers on the map; `air` carries them as cargo
//! until `forces::land` puts them back.

use crate::air::Air;
use crate::core::events::{Boarded, Embark, EventQueue};
use crate::core::ids::AgentId;
use crate::core::math::Scalar;
use crate::forces::Forces;

/// What a soldier takes aboard, and comes back with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rider {
    pub health: Scalar,
    pub suppression: Scalar,
}

/// Takes the soldiers of each squad that boards this tick off the map, for `air::load`. Runs
/// with the tick's dead gone, so only the living board; none do if their helicopter was shot
/// down this tick.
pub fn embark(
    forces: &mut Forces,
    air: &Air,
    embarks: &EventQueue<Embark>,
    boarded: &mut EventQueue<Boarded>,
) {
    for e in embarks {
        if !air.flying(e.aircraft) {
            continue;
        }
        let members: Vec<AgentId> = forces.agents.of_squad(e.squad).map(|(id, _)| id).collect();
        let riders: Vec<Rider> = members
            .into_iter()
            .filter_map(|id| forces.agents.remove(id))
            .map(|a| Rider {
                health: a.health,
                suppression: a.suppression,
            })
            .collect();
        if !riders.is_empty() {
            boarded.push(Boarded {
                squad: e.squad,
                aircraft: e.aircraft,
                riders,
            });
        }
    }
}
