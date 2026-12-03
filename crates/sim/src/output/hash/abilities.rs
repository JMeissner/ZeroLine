//! The state hash of the abilities: their definitions, each side's command points, the
//! strikes in flight, the cooldowns and the effects.

use slotmap::Key;

use crate::abilities::{EffectKind, Effects};
use crate::content::{Action, Content, ImpactPlace, TargetDef};
use crate::core::hash::Fnv1a;
use crate::forces::Side;
use crate::mission::Mission;
use crate::orders::Target;
use crate::world::World;

pub(super) fn hash_defs(h: &mut Fnv1a, content: &Content) {
    for (_, a) in content.abilities() {
        h.bytes(a.id.as_bytes()).u32(a.cost).u32(a.cooldown.0);
        match a.target {
            TargetDef::Area { radius } => h.u8(0).f32(radius),
            TargetDef::Line { length, width } => h.u8(1).f32(length).f32(width),
        };
        for b in &a.timeline {
            h.u32(b.at.0);
            match b.action {
                Action::Impact {
                    place,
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
                    })
                    .u16(index)
                    .u16(of)
                    .f32(radius)
                    .f32(damage)
                    .f32(suppression)
                    .f32(structure_damage),
                Action::Reveal { radius, lasts } => h.u8(1).f32(radius).u32(lasts.0),
            };
        }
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
            Target::Point { at } => h.u8(0).f32(at.x).f32(at.y),
            Target::Line { from, toward } => {
                h.u8(1).f32(from.x).f32(from.y).f32(toward.x).f32(toward.y)
            }
        };
    }
    for ready in w.abilities.cooldowns() {
        h.u32(ready.defender.0).u32(ready.attacker.0);
    }
    hash_effects(h, &w.effects);
}

fn hash_effects(h: &mut Fnv1a, effects: &Effects) {
    for (id, e) in effects.iter() {
        h.u64(id.data().as_ffi()).u8(e.side as u8).u32(e.ends_at.0);
        match e.kind {
            EffectKind::Reveal { at, radius } => h.u8(0).f32(at.x).f32(at.y).f32(radius),
        };
    }
}
