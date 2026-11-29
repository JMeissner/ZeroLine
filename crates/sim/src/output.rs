//! What leaves the simulation: the packed snapshot, the tick's presentation events, and
//! the state hash.

mod events;
mod snapshot;

pub use events::PresentationEvent;
pub use snapshot::{
    AgentLayout, AgentRecord, DestructibleLayout, DestructibleRecord, FogLayout, HeaderLayout,
    Snapshot, SnapshotLayout, Sources, SquadLayout, SquadRecord, View, Visual, pack, side_of,
};

use serde::Serialize;

use crate::behavior::{self, SquadState, Stance};
use crate::combat::Aim;
use crate::content::{Content, Look, Prefers};
use crate::core::hash::Fnv1a;
use crate::forces::Side;
use crate::forces::{SquadOrder, SquadRef};
use crate::map::{DestructibleKind, DestructibleState, GroundKind, Map};
use crate::world::{Events, World};

/// What one `step` reports, besides the snapshot.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct TickOutput {
    pub events: Vec<PresentationEvent>,
}

/// The world as `view` may see it: statuses derived, then packed.
pub fn snapshot(w: &World, view: View) -> Snapshot {
    let summaries = behavior::summarize(&behavior::Picture {
        agents: &w.forces.agents,
        squads: &w.forces.squads,
        stances: &w.behavior.stances,
        fields: &w.flow_fields,
        map: &w.map,
        content: &w.content,
        rally: &w.rally,
    });
    let sources = Sources {
        clock: w.clock,
        forces: &w.forces,
        summaries: &summaries,
        stances: &w.behavior.stances,
        map: &w.map,
        vision: &w.vision,
        content: &w.content,
        rally: &w.rally,
    };
    pack(&sources, view)
}

/// Takes the tick's presentation events and clears every queue for the next tick.
pub fn collect(events: &mut Events) -> TickOutput {
    events.demolish.clear();
    events.map_changed.clear();
    events.explosions.clear();
    events.hits.clear();
    events.deaths.clear();
    events.broke.clear();
    TickOutput {
        events: events.out.drain().collect(),
    }
}

/// A hash of the full simulation state, for native-vs-WASM determinism checks.
/// Derived stores (the spatial hash, rosters, the ground and sight grids, flow fields,
/// squad statuses, occupancy) are left out; everything they come from is in, and so are the
/// fog, the aims, the squads' states and morale and the stances, which depend on earlier
/// ticks. The map and the content are in too, so the tick-0
/// hash catches a file that loads differently.
pub fn state_hash(w: &World) -> u64 {
    let mut h = Fnv1a::default();
    let (state, inc) = w.rng.fingerprint();
    h.u32(w.clock.0).u64(state).u64(inc);
    hash_content(&mut h, &w.content);
    hash_map(&mut h, &w.map);
    for side in Side::BOTH {
        let at = w.rally.get(side);
        h.f32(at.x).f32(at.y);
    }
    for (id, s) in w.forces.squads.iter() {
        let r = SquadRef::of(id);
        h.u32(r.index).u32(r.version).u16(s.unit.0).u8(s.side as u8);
        match s.order {
            SquadOrder::Hold => h.u8(0),
            SquadOrder::MoveTo { to } => h.u8(1).f32(to.x).f32(to.y),
            SquadOrder::Assault { to } => h.u8(2).f32(to.x).f32(to.y),
            SquadOrder::Garrison { building } => h.u8(3).u16(building.0),
        };
        match s.state {
            SquadState::Holding => h.u8(0),
            SquadState::Advancing => h.u8(1),
            SquadState::InContact { until } => h.u8(2).u32(until.0),
            SquadState::Assaulting => h.u8(3),
            SquadState::FallingBack { since } => h.u8(4).u32(since.0),
            SquadState::Routed { since } => h.u8(5).u32(since.0),
        };
        h.f32(s.morale);
    }
    for (id, stance) in w.behavior.stances.iter() {
        h.u64(id_bits(id));
        match stance {
            Stance::Free => h.u8(0),
            Stance::Posted { post } => h.u8(1).f32(post.x).f32(post.y),
            Stance::Seated { building, seat } => h.u8(2).u16(building.0).u8(seat),
        };
    }
    for (id, a) in w.forces.agents.iter() {
        let squad = SquadRef::of(a.squad);
        h.u64(id_bits(id))
            .u32(squad.index)
            .u32(squad.version)
            .f32(a.prev_pos.x)
            .f32(a.prev_pos.y)
            .f32(a.pos.x)
            .f32(a.pos.y)
            .f32(a.heading)
            .f32(a.desired.x)
            .f32(a.desired.y)
            .f32(a.health)
            .f32(a.suppression);
    }
    for (id, aim) in w.combat.aims() {
        h.u64(id_bits(id));
        match *aim {
            Aim::Searching { next_scan } => h.u8(0).u32(next_scan.0),
            Aim::Engaging { target, next_shot } => h.u8(1).u64(id_bits(target)).u32(next_shot.0),
        };
    }
    for (id, candidates) in w.combat.all_candidates() {
        h.u32(SquadRef::of(id).index);
        for &c in candidates {
            h.u32(SquadRef::of(c).index).u32(SquadRef::of(c).version);
        }
    }
    for side in [Side::Defender, Side::Attacker] {
        let fog = w.vision.fog(side);
        for &word in fog.current.words().iter().chain(fog.next.words()) {
            h.u32(word);
        }
    }
    h.finish()
}

fn hash_content(h: &mut Fnv1a, content: &Content) {
    for (_, u) in content.units() {
        h.bytes(u.id.as_bytes())
            .u32(u.squad_size)
            .f32(u.speed)
            .u8(u.movement.0)
            .f32(u.radius)
            .f32(u.health)
            .u8(u.armor)
            .f32(u.sight)
            .u16(u.weapon.0)
            .f32(u.nerve)
            .f32(u.cover_search)
            .u8(u8::from(u.garrison));
    }
    for (_, wp) in content.weapons() {
        h.bytes(wp.id.as_bytes())
            .f32(wp.range)
            .u32(wp.interval.0)
            .u32(wp.aim.0)
            .f32(wp.accuracy.near)
            .f32(wp.accuracy.far)
            .f32(wp.damage)
            .u8(wp.penetration)
            .f32(wp.suppression)
            .u8(match wp.prefers {
                Prefers::Infantry => 0,
                Prefers::Armor => 1,
            })
            .u8(match wp.look {
                Look::Bullet => 0,
                Look::Rocket => 1,
                Look::Shell => 2,
            });
    }
    let c = content.combat();
    for kind in GroundKind::ALL {
        h.u8(u8::from(c.blocks_sight(kind))).f32(c.cover(kind));
    }
    h.f32(c.hill.sight)
        .f32(c.hill.range)
        .f32(c.suppression.recovery)
        .f32(c.suppression.accuracy)
        .f32(c.suppression.fire_rate)
        .f32(c.suppression.speed)
        .f32(c.suppression.suppressed)
        .f32(c.suppression.pinned)
        .f32(c.suppression.prone_cover)
        .f32(c.moving_accuracy)
        .u32(c.scan.0)
        .f32(c.demolition.damage)
        .f32(c.demolition.suppression)
        .f32(c.demolition.margin);
    for (_, c) in content.classes() {
        h.bytes(c.id.as_bytes());
        for kind in GroundKind::ALL {
            match c.cost(kind) {
                Some(f) => h.f32(f),
                None => h.u8(0xff),
            };
        }
    }
    let s = content.steering();
    h.f32(s.turn_rate)
        .f32(s.separation_gap)
        .f32(s.separation_strength)
        .f32(s.spacing)
        .u32(s.lookahead)
        .f32(s.wade_speed);
    let b = content.behavior();
    h.f32(b.casualty)
        .f32(b.suppression)
        .f32(b.recovery)
        .f32(b.calm)
        .f32(b.garrison)
        .f32(b.cascade.radius)
        .f32(b.cascade.shock)
        .f32(b.fall_back)
        .u32(b.fall_back_for.0)
        .f32(b.breaks)
        .u32(b.rout_for.0)
        .f32(b.rout_speed)
        .f32(b.rally)
        .f32(b.contact_suppression)
        .u32(b.contact_memory.0)
        .f32(b.cover_distance);
}

fn hash_map(h: &mut Fnv1a, map: &Map) {
    h.u32(map.terrain.width())
        .u32(map.terrain.height())
        .f32(map.cell_size());
    for &t in map.terrain.as_slice() {
        h.u8(t as u8);
    }
    for id in map.sectors.grid().as_slice() {
        h.u16(id.0);
    }
    for d in map.destructibles() {
        h.u32(d.area.min.x)
            .u32(d.area.min.y)
            .u32(d.area.max.x)
            .u32(d.area.max.y);
        if let DestructibleKind::Building { capacity } = d.kind {
            h.u32(capacity);
        }
        match d.state {
            DestructibleState::Intact { hp } => h.u8(0).f32(hp),
            DestructibleState::Destroyed => h.u8(1),
        };
    }
    for e in &map.entries {
        h.f32(e.at.x).f32(e.at.y);
    }
}

fn id_bits(id: crate::core::ids::AgentId) -> u64 {
    use slotmap::Key;
    id.data().as_ffi()
}

#[cfg(test)]
mod tests;
