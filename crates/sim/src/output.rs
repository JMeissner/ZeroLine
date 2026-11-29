//! What leaves the simulation: the packed snapshot, and the state hash.
//!
//! The snapshot layout is defined **only here**. The client reads it from
//! `SnapshotLayout::CURRENT` (sent over by the worker), never from its own copy.
//!
//! Little-endian (every target is), every field 4-byte aligned, so the client can read
//! it through typed-array views without copying:
//!
//! | Offset          | Field                                        | Type    |
//! |-----------------|----------------------------------------------|---------|
//! | 0               | version                                      | u32     |
//! | 4               | tick                                         | u32     |
//! | 8               | agent count                                  | u32     |
//! | 12 + i·20       | `prev_x`, `prev_y`, x, y                     | 4 × f32 |
//! | 28 + i·20       | style: side in bits 0–7, visual state 8–15   | u32     |

use serde::Serialize;

use crate::core::clock::Tick;
use crate::core::hash::Fnv1a;
use crate::forces::{Agent, Agents};
use crate::map::{DestructibleState, Map};
use crate::world::World;

/// Where each field sits in a packed snapshot. All values are in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct SnapshotLayout {
    pub version: u32,
    pub header_bytes: u32,
    pub agent_stride: u32,
    /// Offsets within one agent record.
    pub prev_x: u32,
    pub prev_y: u32,
    pub x: u32,
    pub y: u32,
    pub style: u32,
}

impl SnapshotLayout {
    pub const CURRENT: SnapshotLayout = SnapshotLayout {
        version: 1,
        header_bytes: 12,
        agent_stride: 20,
        prev_x: 0,
        prev_y: 4,
        x: 8,
        y: 12,
        style: 16,
    };
}

/// A packed, read-only picture of the world after a tick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    bytes: Vec<u8>,
}

impl Snapshot {
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}

/// Packs the agents in store order.
#[allow(clippy::cast_possible_truncation)] // agent counts are far below u32::MAX
pub fn pack(clock: Tick, agents: &Agents) -> Snapshot {
    let layout = SnapshotLayout::CURRENT;
    let mut bytes = Vec::with_capacity(
        layout.header_bytes as usize + agents.len() * layout.agent_stride as usize,
    );
    bytes.extend_from_slice(&layout.version.to_le_bytes());
    bytes.extend_from_slice(&clock.0.to_le_bytes());
    bytes.extend_from_slice(&(agents.len() as u32).to_le_bytes());
    for (_, agent) in agents.iter() {
        // Written in the order of the layout's offsets (0, 4, 8, 12, 16).
        for v in [agent.prev_pos.x, agent.prev_pos.y, agent.pos.x, agent.pos.y] {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        bytes.extend_from_slice(&style(agent).to_le_bytes());
    }
    Snapshot { bytes }
}

/// Side in bits 0–7, visual state in bits 8–15. Visual states (huddled, routing, …) are
/// derived here from stored facts when they arrive in M5; in M1 the state is always 0.
fn style(agent: &Agent) -> u32 {
    u32::from(agent.side as u8)
}

/// A hash of the full simulation state, for native-vs-WASM determinism checks.
/// Derived stores (the spatial hash, the ground grid) are left out; everything they come
/// from is in. The map is in too, so the tick-0 hash catches a map that loads differently.
pub fn state_hash(w: &World) -> u64 {
    let mut h = Fnv1a::default();
    let (state, inc) = w.rng.fingerprint();
    h.u32(w.clock.0).u64(state).u64(inc);
    hash_map(&mut h, &w.map);
    for (id, a) in w.agents.iter() {
        h.u64(id_bits(id))
            .u8(a.side as u8)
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
    for d in &map.destructibles {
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
mod tests {
    use super::*;
    use crate::core::math::vec2;
    use crate::forces::Side;

    fn two_agents() -> Agents {
        let mut agents = Agents::default();
        let mut a = Agent::new(Side::Defender, vec2(1.0, 2.0), 0.0);
        a.pos = vec2(1.5, 2.5);
        agents.spawn(a);
        agents.spawn(Agent::new(Side::Attacker, vec2(-1.0, 0.25), 0.0));
        agents
    }

    #[test]
    fn packs_the_documented_bytes() {
        let bytes = pack(Tick(7), &two_agents()).into_bytes();
        #[rustfmt::skip]
        let expected: Vec<u8> = [
            &1u32.to_le_bytes()[..], &7u32.to_le_bytes(), &2u32.to_le_bytes(),
            // agent 0: prev (1, 2), pos (1.5, 2.5), defender
            &1.0f32.to_le_bytes(), &2.0f32.to_le_bytes(), &1.5f32.to_le_bytes(), &2.5f32.to_le_bytes(), &0u32.to_le_bytes(),
            // agent 1: prev = pos = (-1, 0.25), attacker
            &(-1.0f32).to_le_bytes(), &0.25f32.to_le_bytes(), &(-1.0f32).to_le_bytes(), &0.25f32.to_le_bytes(), &1u32.to_le_bytes(),
        ]
        .concat();
        assert_eq!(bytes, expected);
    }

    #[test]
    fn layout_matches_what_pack_writes() {
        let layout = SnapshotLayout::CURRENT;
        let bytes = pack(Tick(0), &two_agents()).into_bytes();
        assert_eq!(
            bytes.len(),
            (layout.header_bytes + 2 * layout.agent_stride) as usize
        );

        let float_at =
            |at: u32| f32::from_le_bytes(bytes[at as usize..at as usize + 4].try_into().unwrap());
        let word_at =
            |at: u32| u32::from_le_bytes(bytes[at as usize..at as usize + 4].try_into().unwrap());
        let second = layout.header_bytes + layout.agent_stride;
        assert_eq!(word_at(0), layout.version);
        assert!((float_at(layout.header_bytes + layout.x) - 1.5).abs() < f32::EPSILON);
        assert!((float_at(second + layout.prev_y) - 0.25).abs() < f32::EPSILON);
        assert_eq!(word_at(second + layout.style), Side::Attacker as u32);
    }
}
