//! The state hash of the abilities: their definitions (assets and approach included), each
//! side's command points and air entries, the strikes in flight (with their origin), the
//! cooldowns, what each asset has done, and the effects.

use slotmap::Key;

use crate::abilities::{Aimed, Dive, EffectKind, EffectSource, Effects, Origin};
use crate::content::{
    Action, AmmoDef, ApproachDef, Content, ImpactPlace, Quarry, ReachDef, TargetDef,
};
use crate::core::hash::Fnv1a;
use crate::forces::Side;
use crate::mission::Mission;
use crate::world::World;

pub(super) fn hash_defs(h: &mut Fnv1a, content: &Content) {
    for (_, a) in content.abilities() {
        h.bytes(a.id.as_bytes()).u32(a.cost).u32(a.cooldown.0);
        match a.target {
            TargetDef::Area { radius } => h.u8(0).f32(radius),
            TargetDef::Line { length, width } => h.u8(1).f32(length).f32(width),
            TargetDef::Lift { radius } => h.u8(2).f32(radius),
        };
        for b in &a.timeline {
            h.u32(b.at.0);
            match b.action {
                Action::Impact {
                    place,
                    only,
                    spread,
                    index,
                    of,
                    radius,
                    damage,
                    suppression,
                    structure_damage,
                } => h
                    .u8(0)
                    .u8(match place {
                        ImpactPlace::Scatter => 0,
                        ImpactPlace::Along => 1,
                        ImpactPlace::Center => 2,
                        ImpactPlace::Largest => 3,
                        ImpactPlace::Dive => 4,
                    })
                    .u8(match only {
                        Quarry::Any => 0,
                        Quarry::Vehicles => 1,
                    })
                    .f32(spread)
                    .u16(index)
                    .u16(of)
                    .f32(radius)
                    .f32(damage)
                    .f32(suppression)
                    .f32(structure_damage),
                Action::Reveal {
                    radius,
                    lasts,
                    only,
                } => h.u8(1).f32(radius).u32(lasts.0).u8(match only {
                    Quarry::Any => 0,
                    Quarry::Vehicles => 1,
                }),
                Action::Patrol { lasts } => h.u8(2).u32(lasts.0),
                Action::Loiter { lasts } => h.u8(3).u32(lasts.0),
                Action::Pickup { waits } => h.u8(4).u32(waits.0),
                Action::SetDown { waits } => h.u8(5).u32(waits.0),
                Action::Drop { unit, falls } => h.u8(6).u16(unit.0).u32(falls.0),
            };
        }
        match &a.assets {
            None => h.u8(0),
            Some(s) => {
                h.u8(1);
                for k in &s.structures {
                    h.u16(k.0);
                }
                match s.reach {
                    ReachDef::Anywhere => h.u8(0),
                    ReachDef::Within { range } => h.u8(1).f32(range),
                };
                match s.ammo {
                    AmmoDef::Unlimited => h.u8(0),
                    AmmoDef::Rounds { count } => h.u8(1).u32(count),
                }
            }
        };
        match a.approach {
            ApproachDef::None => h.u8(0),
            ApproachDef::Asset => h.u8(1),
            ApproachDef::AirEntry { speed } => h.u8(2).f32(speed),
            ApproachDef::Takeoff { speed } => h.u8(3).f32(speed),
        };
        match a.carrier {
            Some(c) => h.u8(1).u16(c.aircraft.0).u8(c.count),
            None => h.u8(0),
        };
    }
    h.f32(content.territory().ability_speedup);
}

pub(super) fn hash_mission(h: &mut Fnv1a, m: &Mission) {
    for side in Side::BOTH {
        let a = m.abilities.of(side);
        for u in &a.uses {
            h.u16(u.0);
        }
        h.u32(a.points.start)
            .u32(a.points.every.0)
            .u32(a.points.max);
        for &e in &a.air_entries {
            h.u32(u32::try_from(e).unwrap_or(u32::MAX));
        }
        if let Some(unit) = a.paratroopers {
            h.u8(0xa1).u16(unit.0);
        }
    }
}

/// Command points, strikes, cooldowns and effects.
pub(super) fn hash_state(h: &mut Fnv1a, w: &World) {
    for side in Side::BOTH {
        let c = w.economy.command(side);
        h.u32(c.points).u32(c.toward.0);
    }
    for (id, s) in w.abilities.strikes() {
        h.u64(id.data().as_ffi())
            .u16(s.ability.0)
            .u8(s.side as u8)
            .u32(s.cast.0)
            .u16(s.next)
            .u64(s.seed);
        match s.target {
            Aimed::Point { at } => h.u8(0).f32(at.x).f32(at.y),
            Aimed::Line { from, toward } => {
                h.u8(1).f32(from.x).f32(from.y).f32(toward.x).f32(toward.y)
            }
            Aimed::Lift { squad, from, to } => h
                .u8(2)
                .u64(squad.data().as_ffi())
                .f32(from.x)
                .f32(from.y)
                .f32(to.x)
                .f32(to.y),
        };
        match s.origin {
            Origin::Overhead => h.u8(0),
            Origin::From { at } => h.u8(1).f32(at.x).f32(at.y),
        };
        match s.dive {
            Dive::Pending => h.u8(0),
            Dive::On {
                agent,
                at,
                began,
                lands,
            } => h
                .u8(1)
                .u64(agent.data().as_ffi())
                .f32(at.x)
                .f32(at.y)
                .u32(began.0)
                .u32(lands.0),
        };
    }
    for ready in w.abilities.cooldowns() {
        h.u32(ready.defender.0).u32(ready.attacker.0);
    }
    for (id, ability, used) in w.abilities.asset_uses() {
        h.u64(id.data().as_ffi())
            .u16(ability.0)
            .u32(used.ready_at.0)
            .u32(used.fired);
    }
    hash_effects(h, &w.effects);
}

fn hash_effects(h: &mut Fnv1a, effects: &Effects) {
    for (id, e) in effects.iter() {
        h.u64(id.data().as_ffi()).u8(e.side as u8).u32(e.ends_at.0);
        match e.kind {
            EffectKind::Reveal { at, radius } => h.u8(0).f32(at.x).f32(at.y).f32(radius),
            EffectKind::Sweep { at, radius } => h.u8(1).f32(at.x).f32(at.y).f32(radius),
        };
        match e.source {
            EffectSource::Overhead => h.u8(0),
            EffectSource::Carried(id) => h.u8(1).u64(id.data().as_ffi()),
        };
    }
}
