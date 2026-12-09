//! Hashing M16's content and state: emplaced guns, served crews, lobbed shells.

use crate::combat::{Combat, Launcher};
use crate::content::{Crew, Mobility, Trajectory};
use crate::core::hash::Fnv1a;

pub(super) fn hash_mobility(h: &mut Fnv1a, mobility: Mobility) {
    match mobility {
        Mobility::Mobile => h.u8(0),
        Mobility::Emplaced { traverse, shield } => h.u8(1).f32(traverse.arc).f32(shield),
    };
}

pub(super) fn hash_crew(h: &mut Fnv1a, crew: Crew) {
    match crew {
        Crew::All => h.u8(0),
        Crew::Served { guns } => h.u8(1).u32(guns),
    };
}

pub(super) fn hash_trajectory(h: &mut Fnv1a, trajectory: Trajectory) {
    match trajectory {
        Trajectory::Direct => h.u8(0),
        Trajectory::Arc { min_range, flight } => h.u8(1).f32(min_range).u32(flight.0),
    };
}

/// The weapons set up or setting up, the salvos, and the shells in the air, in the order
/// they were fired.
pub(super) fn hash_shells(h: &mut Fnv1a, combat: &Combat) {
    use slotmap::Key;
    for (id, ready_at) in combat.mounts() {
        h.u64(id.data().as_ffi()).u32(ready_at.0);
    }
    for (id, launcher) in combat.launchers() {
        h.u64(id.data().as_ffi());
        match launcher {
            Launcher::Firing { fired } => h.u8(0).u32(fired),
            Launcher::Reloading { since, until } => h.u8(1).u32(since.0).u32(until.0),
        };
    }
    h.u32(u32::try_from(combat.shells().len()).unwrap_or(u32::MAX));
    for s in combat.shells() {
        h.f32(s.at.x)
            .f32(s.at.y)
            .u32(s.lands_at.0)
            .u16(s.weapon.0)
            .u8(s.side as u8);
    }
}
