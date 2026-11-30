//! Presence: how many soldiers of each side stand in each sector. Seated and pinned soldiers
//! count (they're still there); soldiers whose squad is falling back or routed don't. A
//! vehicle counts as one.

use crate::forces::{Forces, PerSide};
use crate::map::Map;
use crate::territory::NOBODY;

/// Recounts `presence` (one entry per sector) from the agents' positions.
pub fn count_presence(presence: &mut [PerSide<u16>], forces: &Forces, map: &Map) {
    presence.fill(NOBODY);
    for (_, agent) in forces.agents.iter() {
        let Some(squad) = forces.squads.get(agent.squad) else {
            continue;
        };
        if squad.state.shaken() {
            continue;
        }
        let sector = map.sectors.sector_at(agent.pos);
        let count = presence[sector.index()].of_mut(squad.side);
        *count = count.saturating_add(1);
    }
}
