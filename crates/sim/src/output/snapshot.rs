//! The packed snapshot (v2). The layout is defined **only here**; the client reads it from
//! `SnapshotLayout::CURRENT` (sent over by the worker), never from its own copy.
//!
//! Little-endian, every field 4-byte aligned, so the client can read it through typed-array
//! views without copying. Sections follow each other: header, agents, squads, destructibles.
//!
//! | Section       | Record                                                             | Bytes |
//! |---------------|--------------------------------------------------------------------|-------|
//! | header        | version, tick, agent count, squad count, destructible count (u32)  | 20    |
//! | agent         | `prev_x`, `prev_y`, x, y (f32); style (u32): side bits 0–7, visual state 8–15, squad slot index 16–31 | 20 |
//! | squad         | ref index, ref version (u32); info (u32): unit bits 0–15, side 16–23, status 24–31; centroid x, y, target x, y (f32) | 28 |
//! | destructible  | state (u32): 0 intact, 1 destroyed                                 | 4     |
//!
//! A holding squad's target is its centroid.

use serde::Serialize;
use slotmap::SecondaryMap;

use crate::behavior::{SquadStatus, SquadSummary};
use crate::core::clock::Tick;
use crate::core::ids::SquadId;
use crate::core::math::{Vec2, vec2};
use crate::forces::{Agent, Forces, Side, SquadOrder, SquadRef};
use crate::map::{DestructibleState, Map};

/// Where each field sits in a packed snapshot. All values are in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct SnapshotLayout {
    pub version: u32,
    pub header: HeaderLayout,
    pub agent: AgentLayout,
    pub squad: SquadLayout,
    pub destructible: DestructibleLayout,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct HeaderLayout {
    pub bytes: u32,
    pub version: u32,
    pub tick: u32,
    pub agent_count: u32,
    pub squad_count: u32,
    pub destructible_count: u32,
}

/// Offsets within one agent record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AgentLayout {
    pub stride: u32,
    pub prev_x: u32,
    pub prev_y: u32,
    pub x: u32,
    pub y: u32,
    pub style: u32,
}

/// Offsets within one squad record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct SquadLayout {
    pub stride: u32,
    pub index: u32,
    pub version: u32,
    pub info: u32,
    pub centroid_x: u32,
    pub centroid_y: u32,
    pub target_x: u32,
    pub target_y: u32,
}

/// Offsets within one destructible record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct DestructibleLayout {
    pub stride: u32,
    pub state: u32,
}

impl SnapshotLayout {
    pub const CURRENT: SnapshotLayout = SnapshotLayout {
        version: 2,
        header: HeaderLayout {
            bytes: 20,
            version: 0,
            tick: 4,
            agent_count: 8,
            squad_count: 12,
            destructible_count: 16,
        },
        agent: AgentLayout {
            stride: 20,
            prev_x: 0,
            prev_y: 4,
            x: 8,
            y: 12,
            style: 16,
        },
        squad: SquadLayout {
            stride: 28,
            index: 0,
            version: 4,
            info: 8,
            centroid_x: 12,
            centroid_y: 16,
            target_x: 20,
            target_y: 24,
        },
        destructible: DestructibleLayout {
            stride: 4,
            state: 0,
        },
    };
}

/// A packed, read-only picture of the world after a tick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    bytes: Vec<u8>,
}

/// One agent record, read back (tests, the harness).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AgentRecord {
    pub prev: Vec2,
    pub pos: Vec2,
    pub side: u8,
    pub squad_slot: u16,
}

/// One squad record, read back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SquadRecord {
    pub squad: SquadRef,
    pub unit: u16,
    pub side: u8,
    pub status: SquadStatus,
    pub centroid: Vec2,
    pub target: Vec2,
}

impl Snapshot {
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    fn word(&self, at: usize) -> u32 {
        u32::from_le_bytes(self.bytes[at..at + 4].try_into().expect("4 bytes"))
    }

    fn float(&self, at: usize) -> f32 {
        f32::from_bits(self.word(at))
    }

    fn count(&self, field: u32) -> usize {
        self.word(field as usize) as usize
    }

    pub fn tick(&self) -> u32 {
        self.word(LAYOUT.header.tick as usize)
    }

    fn squads_start(&self) -> usize {
        LAYOUT.header.bytes as usize
            + self.count(LAYOUT.header.agent_count) * LAYOUT.agent.stride as usize
    }

    #[allow(clippy::cast_possible_truncation)] // packed fields
    pub fn agents(&self) -> impl Iterator<Item = AgentRecord> + '_ {
        let a = LAYOUT.agent;
        (0..self.count(LAYOUT.header.agent_count)).map(move |i| {
            let at = LAYOUT.header.bytes as usize + i * a.stride as usize;
            let f = |o: u32| self.float(at + o as usize);
            let style = self.word(at + a.style as usize);
            AgentRecord {
                prev: vec2(f(a.prev_x), f(a.prev_y)),
                pos: vec2(f(a.x), f(a.y)),
                side: style as u8,
                squad_slot: (style >> 16) as u16,
            }
        })
    }

    #[allow(clippy::cast_possible_truncation)] // packed fields
    pub fn squads(&self) -> impl Iterator<Item = SquadRecord> + '_ {
        let s = LAYOUT.squad;
        let start = self.squads_start();
        (0..self.count(LAYOUT.header.squad_count)).map(move |i| {
            let at = start + i * s.stride as usize;
            let f = |o: u32| self.float(at + o as usize);
            let info = self.word(at + s.info as usize);
            SquadRecord {
                squad: SquadRef {
                    index: self.word(at + s.index as usize),
                    version: self.word(at + s.version as usize),
                },
                unit: info as u16,
                side: (info >> 16) as u8,
                status: SquadStatus::from_code((info >> 24) as u8).expect("a packed status"),
                centroid: vec2(f(s.centroid_x), f(s.centroid_y)),
                target: vec2(f(s.target_x), f(s.target_y)),
            }
        })
    }

    /// Whether each destructible (in map order) is destroyed.
    pub fn destroyed(&self) -> Vec<bool> {
        let start = self.squads_start()
            + self.count(LAYOUT.header.squad_count) * LAYOUT.squad.stride as usize;
        (0..self.count(LAYOUT.header.destructible_count))
            .map(|i| self.word(start + i * LAYOUT.destructible.stride as usize) == 1)
            .collect()
    }
}

const LAYOUT: SnapshotLayout = SnapshotLayout::CURRENT;

/// Packs agents and squads in store order, and destructibles in map order.
#[allow(clippy::cast_possible_truncation)] // counts are far below u32::MAX
pub fn pack(
    clock: Tick,
    forces: &Forces,
    summaries: &SecondaryMap<SquadId, SquadSummary>,
    map: &Map,
) -> Snapshot {
    let (agents, squads, destructibles) = (
        forces.agents.len(),
        forces.squads.len(),
        map.destructibles().len(),
    );
    let mut bytes = Vec::with_capacity(
        LAYOUT.header.bytes as usize
            + agents * LAYOUT.agent.stride as usize
            + squads * LAYOUT.squad.stride as usize
            + destructibles * LAYOUT.destructible.stride as usize,
    );
    let word = |bytes: &mut Vec<u8>, v: u32| bytes.extend_from_slice(&v.to_le_bytes());
    let float = |bytes: &mut Vec<u8>, v: f32| bytes.extend_from_slice(&v.to_le_bytes());

    // Written in the order of the layout's offsets.
    for v in [
        LAYOUT.version,
        clock.0,
        agents as u32,
        squads as u32,
        destructibles as u32,
    ] {
        word(&mut bytes, v);
    }
    for (_, agent) in forces.agents.iter() {
        for v in [agent.prev_pos.x, agent.prev_pos.y, agent.pos.x, agent.pos.y] {
            float(&mut bytes, v);
        }
        let side = forces.squads.get(agent.squad).map_or(0, |s| s.side as u8);
        word(&mut bytes, style(agent, side));
    }
    for (id, squad) in forces.squads.iter() {
        let r = SquadRef::of(id);
        let summary = summaries.get(id).copied().unwrap_or(SquadSummary {
            centroid: Vec2::ZERO,
            agents: 0,
            status: SquadStatus::Holding,
        });
        let target = match squad.order {
            SquadOrder::Hold => summary.centroid,
            SquadOrder::MoveTo { to } => to,
        };
        let info = u32::from(squad.unit.0)
            | (u32::from(squad.side as u8) << 16)
            | (u32::from(summary.status as u8) << 24);
        word(&mut bytes, r.index);
        word(&mut bytes, r.version);
        word(&mut bytes, info);
        for v in [summary.centroid.x, summary.centroid.y, target.x, target.y] {
            float(&mut bytes, v);
        }
    }
    for d in map.destructibles() {
        word(
            &mut bytes,
            u32::from(d.state == DestructibleState::Destroyed),
        );
    }
    Snapshot { bytes }
}

/// Side in bits 0–7, visual state in bits 8–15 (always 0 until M5 derives huddled,
/// routing, …), the squad's slot index in bits 16–31 (so the client can highlight a squad).
fn style(agent: &Agent, side: u8) -> u32 {
    let slot = SquadRef::of(agent.squad).index & 0xffff;
    u32::from(side) | (slot << 16)
}

/// The side a packed side byte stands for.
pub fn side_of(code: u8) -> Option<Side> {
    [Side::Defender, Side::Attacker]
        .into_iter()
        .find(|s| *s as u8 == code)
}
