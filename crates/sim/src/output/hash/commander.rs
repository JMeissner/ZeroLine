//! The state hash of the enemy commander and of the doctrines.

use crate::ai::{Commander, Course, Effort, Fate, Ledger, Leg, Picture, Push, Reserve};
use crate::content::{CallIns, DoctrineTuning, Method};
use crate::core::hash::Fnv1a;

/// The commander's kind, rng, efforts (pushes, probes) and picture.
pub(super) fn hash_commander(h: &mut Fnv1a, commander: &Commander) {
    match commander {
        Commander::Scripted => {
            h.u8(0);
        }
        Commander::Commanded { rng, doctrine } => {
            let (state, inc) = rng.fingerprint();
            h.u8(1).u64(state).u64(inc);
            h.u32(u32::try_from(doctrine.efforts().len()).unwrap_or(u32::MAX));
            for effort in doctrine.efforts() {
                hash_effort(h, effort);
            }
            hash_picture(h, doctrine.picture());
            hash_ledger(h, doctrine.ledger());
            let plan = doctrine.plan();
            h.u32(u32::try_from(plan.at()).unwrap_or(u32::MAX))
                .u32(plan.setbacks());
            match doctrine.course() {
                Course::Starting => {
                    h.u8(0);
                }
                Course::Playing {
                    doctrine,
                    why,
                    pushes,
                } => {
                    h.u8(1)
                        .u32(u32::try_from(doctrine).unwrap_or(u32::MAX))
                        .u8(why as u8)
                        .u32(pushes);
                }
                Course::Changing { doctrine } => {
                    h.u8(2).u32(u32::try_from(doctrine).unwrap_or(u32::MAX));
                }
            }
            for j in doctrine.jitter() {
                h.f32(*j);
            }
            for w in doctrine.worn() {
                h.f32(*w);
            }
            match doctrine.route() {
                crate::ai::Route::Open => h.u8(0),
                crate::ai::Route::Chosen { wave, entry } => h
                    .u8(1)
                    .u16(wave)
                    .u32(u32::try_from(entry).unwrap_or(u32::MAX)),
            };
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
        Effort::Pushing(push) => {
            h.u8(2);
            hash_push(h, *push);
        }
        Effort::Fixing {
            target,
            line,
            since,
            squads,
        } => {
            h.u8(3).u16(target.0).f32(line.x).f32(line.y).u32(since.0);
            hash_squads(h, squads);
        }
        Effort::Thrusting {
            target,
            from,
            since,
            squads,
        } => {
            h.u8(4).u16(target.0).f32(from.x).f32(from.y).u32(since.0);
            hash_squads(h, squads);
        }
        Effort::Decoy { push, squads } => {
            h.u8(5);
            hash_push(h, *push);
            hash_squads(h, squads);
        }
        Effort::Assembling { target, at, since } => {
            h.u8(6).u16(target.0).f32(at.x).f32(at.y).u32(since.0);
        }
        Effort::Sieging {
            target,
            line,
            since,
            seen,
        } => {
            h.u8(7)
                .u16(target.0)
                .f32(line.x)
                .f32(line.y)
                .u32(since.0)
                .u16(*seen);
        }
        Effort::Infiltrating { groups } => {
            h.u8(8).u32(u32::try_from(groups.len()).unwrap_or(u32::MAX));
            for g in groups {
                h.u16(g.target.0)
                    .u16(g.through.0)
                    .f32(g.via.x)
                    .f32(g.via.y)
                    .u8(u8::from(g.leg == Leg::Goal));
                hash_squads(h, &g.squads);
            }
        }
    }
}

fn hash_squads(h: &mut Fnv1a, squads: &[crate::forces::SquadRef]) {
    h.u32(u32::try_from(squads.len()).unwrap_or(u32::MAX));
    for s in squads {
        h.u32(s.index).u32(s.version);
    }
}

fn hash_push(h: &mut Fnv1a, push: Push) {
    match push {
        Push::Gathering {
            target,
            staging,
            since,
            armor,
            resolve,
        } => h
            .u8(1)
            .u16(target.0)
            .f32(staging.x)
            .f32(staging.y)
            .u32(since.0)
            .u8(u8::from(resolve == crate::ai::Resolve::Shifted))
            .u8(u8::from(armor)),
        Push::Baiting {
            target,
            staging,
            sent,
            armor,
        } => h
            .u8(3)
            .u16(target.0)
            .f32(staging.x)
            .f32(staging.y)
            .u32(sent.0)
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
        for r in s.roles {
            h.u16(r);
        }
    }
    let known = picture.known();
    h.u32(u32::try_from(known.aa().len()).unwrap_or(u32::MAX));
    for k in known.aa() {
        h.u16(k.unit.0)
            .f32(k.at.x)
            .f32(k.at.y)
            .u16(k.shooters)
            .u32(k.seen.0);
    }
    h.u32(u32::try_from(known.buildings().len()).unwrap_or(u32::MAX));
    for k in known.buildings() {
        h.u16(k.def.0).f32(k.at.x).f32(k.at.y);
        match k.fate {
            Fate::Gone => h.u8(0),
            Fate::Standing { struck } => h.u8(1).f32(struck),
        };
    }
}

fn hash_ledger(h: &mut Fnv1a, ledger: &Ledger) {
    h.u32(u32::try_from(ledger.held().len()).unwrap_or(u32::MAX));
    for held in ledger.held() {
        h.u32(held.squad.index)
            .u32(held.squad.version)
            .u32(held.soldiers)
            .u16(held.sector.0);
    }
    for loss in ledger.losses() {
        h.u32(loss.soldiers).u32(loss.at.0);
    }
    for (ability, s) in ledger.strikes() {
        h.u16(ability.0)
            .f32(s.at.x)
            .f32(s.at.y)
            .u16(s.sector.0)
            .u32(s.cast.0);
    }
}

pub(super) fn hash_doctrine(h: &mut Fnv1a, d: &DoctrineTuning) {
    let (target, timing, push) = (d.target, d.timing, d.push);
    let weights = target.weights;
    h.bytes(d.id.as_bytes()).u32(d.period.0);
    match d.method {
        Method::Mass { axes } => {
            h.u8(0).u32(u32::try_from(axes).unwrap_or(u32::MAX));
        }
        Method::Probe(p) => {
            let r = p.resistance;
            h.u8(1)
                .u32(u32::try_from(p.width).unwrap_or(u32::MAX))
                .u32(u32::try_from(p.squads).unwrap_or(u32::MAX))
                .u32(p.time.0)
                .f32(r.losses)
                .f32(r.seen)
                .f32(r.progress);
        }
        Method::Broad { most } => {
            h.u8(2).u32(u32::try_from(most).unwrap_or(u32::MAX));
        }
        Method::PinAndFlank { anvil } => {
            h.u8(3).f32(anvil);
        }
        Method::Bypass => {
            h.u8(4);
        }
        Method::Feint { decoy, warning } => {
            h.u8(5).f32(decoy).u32(warning.0);
        }
        Method::Siege { cracked, max } => {
            h.u8(6).f32(cracked).u32(max.0);
        }
        Method::Infiltrate { squads, groups } => {
            h.u8(7)
                .u32(u32::try_from(squads).unwrap_or(u32::MAX))
                .u32(u32::try_from(groups).unwrap_or(u32::MAX));
        }
    }
    h.u32(target.memory.0)
        .f32(target.tie)
        .f32(weights.weakness)
        .f32(weights.depth)
        .f32(weights.reach)
        .f32(weights.persistence)
        .f32(weights.armor_safety)
        .f32(weights.fresh)
        .u32(timing.staging_min.0)
        .u32(timing.staging_max.0)
        .f32(timing.staging_size)
        .f32(timing.launch)
        .f32(timing.bait.map_or(0.0, |b| b.share))
        .u32(timing.bait.map_or(0, |b| b.wait.0))
        .f32(push.reserve)
        .f32(push.commit_capture)
        .f32(push.spent)
        .u32(push.attack_max.0)
        .f32(push.fire_support.standoff)
        .f32(push.fire_support.scoot);
    hash_support(h, &d.support);
    match push.escort {
        None => h.u8(0),
        Some(e) => h.u8(1).f32(e.standoff).f32(e.spacing),
    };
    let t = d.traits;
    h.f32(t.learns.map_or(0.0, |l| l.spread))
        .f32(t.adapts.map_or(-1.0, |a| a.shift))
        .u32(t.adapts.map_or(0, |a| a.exploit.0));
    let f = d.fit;
    for v in [
        f.base,
        f.armor,
        f.anti_tank,
        f.mg,
        f.shelled,
        f.setbacks,
        f.artillery,
        f.wide,
        f.repeat,
    ] {
        h.f32(v);
    }
}

fn hash_support(h: &mut Fnv1a, s: &CallIns) {
    match s.bombard {
        None => h.u8(0),
        Some(b) => h.u8(1).u16(b.ability.0).u32(b.min).f32(b.clear),
    };
    match s.air_strike {
        None => h.u8(0),
        Some(b) => h.u8(1).u16(b.ability.0).u32(b.min).f32(b.clear),
    };
    match s.drone {
        None => h.u8(0),
        Some(dr) => h.u8(1).u16(dr.ability.0).u32(dr.stale.0),
    };
    for list in [&s.strafe, &s.precision] {
        h.u32(u32::try_from(list.len()).unwrap_or(u32::MAX));
        for b in list {
            h.u16(b.ability.0).u32(b.min).f32(b.clear);
        }
    }
    for list in [&s.suppress, &s.hunt] {
        h.u32(u32::try_from(list.len()).unwrap_or(u32::MAX));
        for at in list {
            h.u16(at.ability.0).f32(at.clear);
        }
    }
    match s.drop {
        None => h.u8(0),
        Some(dr) => h.u8(1).u16(dr.ability.0).u32(dr.most),
    };
    match s.air {
        None => h.u8(0),
        Some(a) => h.u8(1).f32(a.risk).u32(a.memory.0),
    };
}
