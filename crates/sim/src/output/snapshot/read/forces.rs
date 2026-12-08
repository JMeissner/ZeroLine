//! Reading a snapshot's agent and squad records back.

use crate::behavior::SquadStatus;
use crate::core::math::{Scalar, TAU, Vec2, vec2};
use crate::forces::SquadRef;
use crate::output::snapshot::{LAYOUT, Mount, Snapshot, Visual};

/// One agent record, read back (tests, the harness).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AgentRecord {
    pub prev: Vec2,
    pub pos: Vec2,
    pub side: u8,
    pub visual: Visual,
    pub seated: bool,
    /// Whether its weapon is set up (a mortar).
    pub mount: Mount,
    pub squad_slot: u16,
    /// Where it faces, radians (0–τ, to a 65536th of a turn).
    pub heading: Scalar,
    /// Where its weapon points, radians.
    pub bearing: Scalar,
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
    /// The zone or building its order holds (own squads; `None` for an enemy's).
    pub post: SquadPost,
}

/// A squad's post, read back from its post word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SquadPost {
    None,
    /// The zone's ref index.
    Zone {
        index: u32,
    },
    /// The destructible's index, in map order.
    Building {
        index: u32,
    },
}

impl SquadPost {
    pub fn from_word(word: u32) -> SquadPost {
        let index = word >> 8;
        match word & 0xff {
            1 => SquadPost::Zone { index },
            2 => SquadPost::Building { index },
            _ => SquadPost::None,
        }
    }
}

impl Snapshot {
    #[allow(clippy::cast_possible_truncation)] // packed fields
    pub fn agents(&self) -> impl Iterator<Item = AgentRecord> + '_ {
        let a = LAYOUT.agent;
        (0..self.count(LAYOUT.header.agent_count)).map(move |i| {
            let at = LAYOUT.header.bytes as usize + i * a.stride as usize;
            let f = |o: u32| self.float(at + o as usize);
            let style = self.word(at + a.style as usize);
            let facing = self.word(at + a.facing as usize);
            let turn = |w: u32| Scalar::from((w & 0xffff) as u16) / 65536.0 * TAU;
            AgentRecord {
                prev: vec2(f(a.prev_x), f(a.prev_y)),
                pos: vec2(f(a.x), f(a.y)),
                side: style as u8,
                visual: Visual::from_code(((style >> 8) & 0xf) as u8).expect("a packed visual"),
                seated: style & (1 << 12) != 0,
                mount: Mount::from_code(((style >> 13) & 0x3) as u8).expect("a packed mount"),
                squad_slot: (style >> 16) as u16,
                heading: turn(facing),
                bearing: turn(facing >> 16),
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
                post: SquadPost::from_word(self.word(at + s.post as usize)),
            }
        })
    }
}
