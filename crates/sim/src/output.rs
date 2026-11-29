//! What leaves the simulation: the packed snapshot, the tick's presentation events, and
//! the state hash.

mod events;
mod snapshot;

pub use events::PresentationEvent;
pub use snapshot::{
    AgentLayout, AgentRecord, DestructibleLayout, HeaderLayout, Snapshot, SnapshotLayout,
    SquadLayout, SquadRecord, pack, side_of,
};

use serde::Serialize;

use crate::content::Content;
use crate::core::hash::Fnv1a;
use crate::forces::{SquadOrder, SquadRef};
use crate::map::{DestructibleState, GroundKind, Map};
use crate::world::{Events, World};

/// What one `step` reports, besides the snapshot.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct TickOutput {
    pub events: Vec<PresentationEvent>,
}

/// Takes the tick's presentation events and clears every queue for the next tick.
pub fn collect(events: &mut Events) -> TickOutput {
    events.demolish.clear();
    events.map_changed.clear();
    TickOutput {
        events: events.out.drain().collect(),
    }
}

/// A hash of the full simulation state, for native-vs-WASM determinism checks.
/// Derived stores (the spatial hash, the ground grid, flow fields, squad statuses) are left
/// out; everything they come from is in. The map and the content are in too, so the tick-0
/// hash catches a file that loads differently.
pub fn state_hash(w: &World) -> u64 {
    let mut h = Fnv1a::default();
    let (state, inc) = w.rng.fingerprint();
    h.u32(w.clock.0).u64(state).u64(inc);
    hash_content(&mut h, &w.content);
    hash_map(&mut h, &w.map);
    for (id, s) in w.forces.squads.iter() {
        let r = SquadRef::of(id);
        h.u32(r.index).u32(r.version).u16(s.unit.0).u8(s.side as u8);
        match s.order {
            SquadOrder::Hold => h.u8(0),
            SquadOrder::MoveTo { to } => h.u8(1).f32(to.x).f32(to.y),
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
            .f32(a.desired.y);
    }
    h.finish()
}

fn hash_content(h: &mut Fnv1a, content: &Content) {
    for (_, u) in content.units() {
        h.bytes(u.id.as_bytes())
            .u32(u.squad_size)
            .f32(u.speed)
            .u8(u.movement.0)
            .f32(u.radius);
    }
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
