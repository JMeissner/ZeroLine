//! Which enemy aircraft each side tracks (plan M18): those within `air.sight` (on the
//! ground, m) of one of its squads' middles. AA fires only at what its side tracks, and the
//! snapshot shows a side only those. Rebuilt every tick, in the order they took off.

use crate::air::Air;
use crate::content::Content;
use crate::forces::{Rosters, Side, Squads};
use crate::vision::Vision;

pub fn track(
    vision: &mut Vision,
    air: &Air,
    squads: &Squads,
    rosters: &Rosters,
    content: &Content,
) {
    let sight = content.air().sight;
    for side in Side::BOTH {
        let tracked = &mut vision.tracked[side as usize];
        tracked.clear();
        if air.is_empty() {
            continue;
        }
        for (id, a) in air.iter().filter(|(_, a)| a.side != side) {
            let seen = squads.iter().any(|(sid, s)| {
                s.side == side
                    && rosters
                        .get(sid)
                        .is_some_and(|r| (r.centroid - a.pos).length() <= sight + r.extent)
            });
            if seen {
                tracked.push(id);
            }
        }
    }
}
