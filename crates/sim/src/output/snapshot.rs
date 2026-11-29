//! The packed snapshot (v4). The layout is defined **only here**; the client reads it from
//! `SnapshotLayout::CURRENT` (sent over by the worker), never from its own copy.
//!
//! Little-endian, every field 4-byte aligned, so the client can read it through typed-array
//! views without copying. Sections follow each other: header, agents, squads,
//! destructibles, fog.
//!
//! | Section       | Record                                                             | Bytes |
//! |---------------|--------------------------------------------------------------------|-------|
//! | header        | version, tick, agent count, squad count, destructible count, viewer (0 defender, 1 attacker, 255 all), fog words (u32) | 28 |
//! | agent         | `prev_x`, `prev_y`, x, y (f32); style (u32): side bits 0–7, visual state 8–11 (0 steady, 1 suppressed, 2 pinned, 3 routing), seated bit 12, squad slot index 16–31 | 20 |
//! | squad         | ref index, ref version (u32); info (u32): unit bits 0–15, side 16–23, status 24–31; strength (u32): alive bits 0–15, mean suppression × 255 bits 16–23, morale × 255 bits 24–31 (own squads; 0 for enemies); centroid x, y, target x, y (f32) | 32 |
//! | destructible  | state (u32): destroyed bit 0, holder's side bits 8–15 (255 none), seated soldiers bits 16–31 | 4 |
//! | fog           | one bit per sight cell, row by row (bit `i % 32` of word `i / 32`): the viewer sees it | 4 per word |
//!
//! The snapshot is **fog-filtered** for its `View`: it holds the viewer's own agents and the
//! enemy agents the viewer's side sees. An enemy squad appears only with a visible member,
//! with the visible members' count and centroid, status `Routed` or `Pinned` when it is
//! (that's visible from across the field) and `Unknown` otherwise, morale 0, and its
//! centroid as target (no enemy orders leak). A building the enemy holds counts only the
//! occupants the viewer sees, and shows the holder only if one is seen. `View::All` holds
//! everyone, and no fog words.
//!
//! An own squad's target is where it's headed (`behavior::objective`: its order's target,
//! its building, or the rally point when it falls back); a holding squad's is its centroid.

mod pack;

pub use pack::pack;

use serde::{Deserialize, Serialize};

use crate::behavior::SquadStatus;
use crate::core::math::{Vec2, vec2};
use crate::forces::{Side, SquadRef};

pub use pack::Sources;

/// How an agent is drawn: derived from its suppression and its squad's state when packing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Visual {
    Steady = 0,
    Suppressed = 1,
    Pinned = 2,
    Routing = 3,
}

impl Visual {
    pub fn from_code(code: u8) -> Option<Visual> {
        [
            Visual::Steady,
            Visual::Suppressed,
            Visual::Pinned,
            Visual::Routing,
        ]
        .into_iter()
        .find(|v| *v as u8 == code)
    }
}

/// The side code of "nobody" in a destructible's state word.
pub(crate) const NO_SIDE: u32 = 255;

/// Whose picture of the battle a snapshot is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum View {
    /// What `side` sees: its own forces, and the enemies in its fog.
    Side { side: Side },
    /// Everything, without fog (debug, harness, tests).
    All,
}

impl View {
    pub fn of(side: Side) -> View {
        View::Side { side }
    }

    /// The header's viewer code.
    pub fn code(self) -> u32 {
        match self {
            View::Side { side } => u32::from(side as u8),
            View::All => ALL_CODE,
        }
    }
}

const ALL_CODE: u32 = 255;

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
    pub fog: FogLayout,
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
    pub viewer: u32,
    pub fog_words: u32,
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
    pub strength: u32,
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

/// The fog section: `fogWords` words of `stride` bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct FogLayout {
    pub stride: u32,
}

impl SnapshotLayout {
    pub const CURRENT: SnapshotLayout = SnapshotLayout {
        version: 4,
        header: HeaderLayout {
            bytes: 28,
            version: 0,
            tick: 4,
            agent_count: 8,
            squad_count: 12,
            destructible_count: 16,
            viewer: 20,
            fog_words: 24,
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
            stride: 32,
            index: 0,
            version: 4,
            info: 8,
            strength: 12,
            centroid_x: 16,
            centroid_y: 20,
            target_x: 24,
            target_y: 28,
        },
        destructible: DestructibleLayout {
            stride: 4,
            state: 0,
        },
        fog: FogLayout { stride: 4 },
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
    pub visual: Visual,
    pub seated: bool,
    pub squad_slot: u16,
}

/// One squad record, read back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SquadRecord {
    pub squad: SquadRef,
    pub unit: u16,
    pub side: u8,
    pub status: SquadStatus,
    /// Living soldiers (for an enemy squad: the visible ones).
    pub alive: u16,
    /// Their mean suppression, × 255.
    pub suppression: u8,
    /// × 255 (0 for an enemy squad).
    pub morale: u8,
    pub centroid: Vec2,
    pub target: Vec2,
}

/// One destructible record, read back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DestructibleRecord {
    pub destroyed: bool,
    /// The side with soldiers inside, as far as the viewer knows.
    pub holder: Option<Side>,
    /// Soldiers inside (for an enemy garrison: the ones the viewer sees).
    pub seated: u16,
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

    /// Whose picture it is.
    pub fn view(&self) -> View {
        match self.word(LAYOUT.header.viewer as usize) {
            0 => View::of(Side::Defender),
            1 => View::of(Side::Attacker),
            _ => View::All,
        }
    }

    fn squads_start(&self) -> usize {
        LAYOUT.header.bytes as usize
            + self.count(LAYOUT.header.agent_count) * LAYOUT.agent.stride as usize
    }

    fn destructibles_start(&self) -> usize {
        self.squads_start() + self.count(LAYOUT.header.squad_count) * LAYOUT.squad.stride as usize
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
                visual: Visual::from_code(((style >> 8) & 0xf) as u8).expect("a packed visual"),
                seated: style & (1 << 12) != 0,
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
            let strength = self.word(at + s.strength as usize);
            SquadRecord {
                squad: SquadRef {
                    index: self.word(at + s.index as usize),
                    version: self.word(at + s.version as usize),
                },
                unit: info as u16,
                side: (info >> 16) as u8,
                status: SquadStatus::from_code((info >> 24) as u8).expect("a packed status"),
                alive: strength as u16,
                suppression: (strength >> 16) as u8,
                morale: (strength >> 24) as u8,
                centroid: vec2(f(s.centroid_x), f(s.centroid_y)),
                target: vec2(f(s.target_x), f(s.target_y)),
            }
        })
    }

    /// Whether each destructible (in map order) is destroyed.
    pub fn destroyed(&self) -> Vec<bool> {
        self.destructibles().map(|d| d.destroyed).collect()
    }

    /// Each destructible, in map order.
    #[allow(clippy::cast_possible_truncation)] // packed fields
    pub fn destructibles(&self) -> impl Iterator<Item = DestructibleRecord> + '_ {
        let start = self.destructibles_start();
        (0..self.count(LAYOUT.header.destructible_count)).map(move |i| {
            let state = self.word(start + i * LAYOUT.destructible.stride as usize);
            DestructibleRecord {
                destroyed: state & 1 != 0,
                holder: side_of(((state >> 8) & 0xff) as u8),
                seated: (state >> 16) as u16,
            }
        })
    }

    /// The fog words (empty for `View::All`).
    pub fn fog(&self) -> Vec<u32> {
        let start = self.destructibles_start()
            + self.count(LAYOUT.header.destructible_count) * LAYOUT.destructible.stride as usize;
        (0..self.count(LAYOUT.header.fog_words))
            .map(|i| self.word(start + i * LAYOUT.fog.stride as usize))
            .collect()
    }
}

const LAYOUT: SnapshotLayout = SnapshotLayout::CURRENT;

/// The side a packed side byte stands for.
pub fn side_of(code: u8) -> Option<Side> {
    [Side::Defender, Side::Attacker]
        .into_iter()
        .find(|s| *s as u8 == code)
}
