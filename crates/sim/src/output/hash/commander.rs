//! The state hash of the enemy commander and of the doctrines.

use crate::ai::{Commander, Push, Reserve};
use crate::core::hash::Fnv1a;

/// The commander's kind, rng, push and picture.
pub(super) fn hash_commander(h: &mut Fnv1a, commander: &Commander) {
    let Commander::Steamroller { rng, doctrine } = commander else {
        h.u8(0);
        return;
    };
    let (state, inc) = rng.fingerprint();
    h.u8(1).u64(state).u64(inc);
    match doctrine.push() {
        Push::Waiting => h.u8(0),
        Push::Gathering {
            target,
            staging,
            since,
            armor,
        } => h
            .u8(1)
            .u16(target.0)
            .f32(staging.x)
            .f32(staging.y)
            .u32(since.0)
            .u8(u8::from(armor)),
        Push::Attacking {
            target,
            staging,
            since,
            launched,
            reserve,
        } => h
            .u8(2)
            .u16(target.0)
            .f32(staging.x)
            .f32(staging.y)
            .u32(since.0)
            .u32(launched)
            .u8(u8::from(reserve == Reserve::Committed)),
    };
    for s in doctrine.picture().sightings() {
        h.u16(s.soldiers).u32(s.at.0);
    }
}

pub(super) fn hash_doctrine(h: &mut Fnv1a, d: &crate::content::DoctrineTuning) {
    let weights = d.weights;
    h.bytes(d.id.as_bytes())
        .u32(d.period.0)
        .u32(d.staging_min.0)
        .u32(d.staging_max.0)
        .f32(d.staging_size)
        .f32(d.launch)
        .f32(d.reserve)
        .f32(d.commit_capture)
        .f32(d.spent)
        .u32(d.attack_max.0)
        .u32(d.memory.0)
        .f32(d.tie)
        .f32(weights.weakness)
        .f32(weights.depth)
        .f32(weights.reach)
        .f32(weights.persistence);
    match d.bombard {
        None => h.u8(0),
        Some(b) => h.u8(1).u16(b.ability.0).u32(b.min).f32(b.clear),
    };
}
