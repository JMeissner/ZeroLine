//! Flattening: a soldier of a movement class a structure is `crushedBy` standing on one of
//! its cells (a vehicle on barbed wire; positions from the start of the tick, as for mines)
//! asks for that piece to be gone with a `Clear`, which `map::build` carries out. Either
//! side's: a vehicle flattens its own side's wire too.

use crate::content::Content;
use crate::core::events::{Clear, EventQueue};
use crate::forces::Forces;
use crate::map::{Ground, Map};

pub fn crush(map: &Map, forces: &Forces, content: &Content, clears: &mut EventQueue<Clear>) {
    // Nothing on the map can be flattened: no need to look at the soldiers.
    let crushable = |def| {
        content
            .classes()
            .any(|(class, _)| content.structure(def).crushed_by(class))
    };
    if !map.structures().iter().any(|(_, s)| crushable(s.def)) {
        return;
    }
    for (_, agent) in forces.agents.iter() {
        let Some(squad) = forces.squads.get(agent.squad) else {
            continue;
        };
        let Some(cell) = map.cell_at(agent.pos) else {
            continue;
        };
        let Ground::Structure { id, .. } = *map.ground().get(cell) else {
            continue;
        };
        let Some(s) = map.structure(id) else {
            continue;
        };
        let class = content.unit(squad.unit).movement;
        if content.structure(s.def).crushed_by(class) && !clears.iter().any(|c| c.structure == id) {
            clears.push(Clear { structure: id });
        }
    }
}

#[cfg(test)]
mod tests;
