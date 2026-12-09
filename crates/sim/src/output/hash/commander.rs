//! The state hash of the enemy commander and of the doctrines.

use crate::ai::{Commander, Effort, Picture, Push, Reserve};
use crate::content::Plan;
use crate::core::hash::Fnv1a;

/// The commander's kind, rng, plan (pushes, probes) and picture.
pub(super) fn hash_commander(h: &mut Fnv1a, commander: &Commander) {
    match commander {
        Commander::Scripted => {
            h.u8(0);
        }
        Commander::Steamroller { rng, doctrine } => {
            let (state, inc) = rng.fingerprint();
            h.u8(1).u64(state).u64(inc);
            hash_push(h, doctrine.push());
            hash_picture(h, doctrine.picture());
        }
        Commander::ReconInForce { rng, doctrine } => {
            let (state, inc) = rng.fingerprint();
            h.u8(2).u64(state).u64(inc);
            for effort in doctrine.efforts() {
                hash_effort(h, effort);
            }
            hash_picture(h, doctrine.picture());
        }
    }
}

fn hash_effort(h: &mut Fnv1a, effort: &Effort) {
    match effort {
        Effort::Waiting => {
            h.u8(0);
        }
        Effort::Probing {
            since,
            assembly,
            probes,
        } => {
            h.u8(1).u32(since.0).f32(assembly.x).f32(assembly.y);
            h.u32(u32::try_from(probes.len()).unwrap_or(u32::MAX));
            for p in probes {
                h.u16(p.target.0).u32(p.launched);
                h.u32(u32::try_from(p.squads.len()).unwrap_or(u32::MAX));
                for s in &p.squads {
                    h.u32(s.index).u32(s.version);
                }
            }
        }
        Effort::Striking(push) => {
            h.u8(2);
            hash_push(h, *push);
        }
    }
}

fn hash_push(h: &mut Fnv1a, push: Push) {
    match push {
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
}

fn hash_picture(h: &mut Fnv1a, picture: &Picture) {
    for s in picture.sightings() {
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
        .f32(weights.persistence)
        .f32(d.fire_support.standoff)
        .f32(d.fire_support.scoot);
    match d.bombard {
        None => h.u8(0),
        Some(b) => h.u8(1).u16(b.ability.0).u32(b.min).f32(b.clear),
    };
    // A steamroller's hash is what it was before plans; a probe adds its probing.
    if let Plan::Probe(p) = d.plan {
        let r = p.resistance;
        h.u8(2)
            .u32(u32::try_from(p.width).unwrap_or(u32::MAX))
            .u32(u32::try_from(p.squads).unwrap_or(u32::MAX))
            .u32(p.time.0)
            .f32(r.losses)
            .f32(r.seen)
            .f32(r.progress);
    }
}
