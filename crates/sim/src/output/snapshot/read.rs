//! Reading a packed snapshot back: for tests, the harness and the bench. The client reads
//! it in TypeScript (`client/src/bridge/snapshot.ts`), from the same layout.

use crate::behavior::SquadStatus;
use crate::core::math::{Scalar, TAU, Vec2, vec2};
use crate::forces::{Side, SquadRef};
use crate::map::{CellArea, StructureRef};
use crate::mission::Phase;
use crate::objectives::{LossReason, Outcome, WinReason};
use crate::output::snapshot::{LAYOUT, Snapshot, View, Visual, side_of};
use crate::zones::ZoneRef;

mod abilities;

pub use abilities::{AbilityRecord, CommandRecord, EffectRecord, StrikeRecord};

/// One agent record, read back (tests, the harness).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AgentRecord {
    pub prev: Vec2,
    pub pos: Vec2,
    pub side: u8,
    pub visual: Visual,
    pub seated: bool,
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
}

/// One destructible record, read back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DestructibleRecord {
    pub destroyed: bool,
    /// The viewer's wiring of a bridge, × 127 (127: wired).
    pub wiring: u8,
    /// The side with soldiers inside, as far as the viewer knows.
    pub holder: Option<Side>,
    /// Soldiers inside (for an enemy garrison: the ones the viewer sees).
    pub seated: u16,
}

/// One zone record, read back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZoneRecord {
    pub zone: ZoneRef,
    pub area: CellArea,
    /// Squads ordered to hold it.
    pub squads: u32,
}

/// One sector record, read back. The same for every view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SectorRecord {
    pub holder: Side,
    /// × 255.
    pub capture: u8,
    pub contested: bool,
    pub supplied: bool,
    pub forward: bool,
}

/// One structure record, read back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StructureRecord {
    pub structure: StructureRef,
    /// Index into the catalog's structures.
    pub def: u16,
    pub side: Option<Side>,
    pub area: CellArea,
    pub charges: u32,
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

    fn zones_start(&self) -> usize {
        self.destructibles_start()
            + self.count(LAYOUT.header.destructible_count) * LAYOUT.destructible.stride as usize
    }

    fn structures_start(&self) -> usize {
        self.zones_start() + self.count(LAYOUT.header.zone_count) * LAYOUT.zone.stride as usize
    }

    fn sectors_start(&self) -> usize {
        self.structures_start()
            + self.count(LAYOUT.header.structure_count) * LAYOUT.structure.stride as usize
    }

    fn fog_start(&self) -> usize {
        self.effects_start()
            + self.count(LAYOUT.header.effect_count) * LAYOUT.effect.stride as usize
    }

    /// Every sector, in map order.
    #[allow(clippy::cast_possible_truncation)] // packed fields
    pub fn sectors(&self) -> impl Iterator<Item = SectorRecord> + '_ {
        let start = self.sectors_start();
        (0..self.count(LAYOUT.header.sector_count)).map(move |i| {
            let state = self.word(start + i * LAYOUT.sector.stride as usize);
            SectorRecord {
                holder: side_of(state as u8).expect("a packed holder"),
                capture: (state >> 8) as u8,
                contested: state & (1 << 16) != 0,
                supplied: state & (1 << 17) != 0,
                forward: state & (1 << 18) != 0,
            }
        })
    }

    /// The attacker's momentum, × 255.
    pub fn momentum(&self) -> u32 {
        self.word(LAYOUT.header.momentum as usize)
    }

    /// Waves arrived, and in total.
    pub fn waves(&self) -> (u32, u32) {
        (
            self.word(LAYOUT.header.waves_arrived as usize),
            self.word(LAYOUT.header.waves_total as usize),
        )
    }

    /// Ticks to the next wave at the current momentum; `None` when none is coming (or in
    /// prep, before the first).
    pub fn next_wave(&self) -> Option<u32> {
        let v = self.word(LAYOUT.header.next_wave as usize);
        (v != crate::output::snapshot::NO_WAVE).then_some(v)
    }

    /// The enemy commander's plan, as the defender knows it.
    pub fn intel(&self) -> crate::ai::Intel {
        use crate::ai::{Intel, Reserve};
        use crate::core::ids::SectorId;
        let v = self.word(LAYOUT.header.intel as usize);
        let at = vec2(
            self.float(LAYOUT.header.intel_x as usize),
            self.float(LAYOUT.header.intel_y as usize),
        );
        #[allow(clippy::cast_possible_truncation)] // packed fields
        let sector = SectorId((v >> 8) as u16);
        match v & 0xff {
            1 => Intel::Massing {
                sector,
                at,
                armor: v & (1 << 24) != 0,
            },
            2 => Intel::Attacking {
                sector,
                from: at,
                reserve: if v & (1 << 25) != 0 {
                    Reserve::Committed
                } else {
                    Reserve::Held
                },
            },
            _ => Intel::Quiet,
        }
    }

    /// The phase: `Prep`, the assault or resolved (the ticks aren't packed: `Tick(0)`).
    pub fn phase(&self) -> Phase {
        let zero = crate::core::clock::Tick(0);
        match (self.word(LAYOUT.header.phase as usize), self.outcome()) {
            (0, _) => Phase::Prep,
            (2, Some(outcome)) => Phase::Resolved {
                since: zero,
                at: zero,
                outcome,
            },
            _ => Phase::Assault { since: zero },
        }
    }

    /// How the battle ended, from the objective word; `None` before it's over.
    #[allow(clippy::cast_possible_truncation)] // packed fields
    pub fn outcome(&self) -> Option<Outcome> {
        let v = self.word(LAYOUT.header.objective as usize);
        let reason = (v >> 8) & 0xff;
        match v & 0xff {
            1 => [
                WinReason::Held,
                WinReason::AttackSpent,
                WinReason::BridgesDown,
            ]
            .into_iter()
            .find(|r| r.code() == reason)
            .map(|reason| Outcome::Won { reason }),
            2 => {
                let sector = crate::core::ids::SectorId((v >> 16) as u16);
                [
                    LossReason::SectorLost { sector },
                    LossReason::ForceGone,
                    LossReason::BridgesStanding,
                ]
                .into_iter()
                .find(|r| r.code() == reason)
                .map(|reason| Outcome::Lost { reason })
            }
            _ => None,
        }
    }

    /// Ticks left on the objective's clock (`NO_CLOCK` when none is running).
    pub fn ticks_left(&self) -> u32 {
        self.word(LAYOUT.header.ticks_left as usize)
    }

    /// The viewer's budget left.
    pub fn budget(&self) -> u32 {
        self.word(LAYOUT.header.budget as usize)
    }

    fn area(&self, origin: usize, size: usize) -> CellArea {
        let (o, s) = (self.word(origin), self.word(size));
        CellArea {
            x: o & 0xffff,
            y: o >> 16,
            width: s & 0xffff,
            height: s >> 16,
        }
    }

    /// The zones the viewer may see, in store order.
    pub fn zones(&self) -> impl Iterator<Item = ZoneRecord> + '_ {
        let z = LAYOUT.zone;
        let start = self.zones_start();
        (0..self.count(LAYOUT.header.zone_count)).map(move |i| {
            let at = start + i * z.stride as usize;
            ZoneRecord {
                zone: ZoneRef {
                    index: self.word(at + z.index as usize),
                    version: self.word(at + z.version as usize),
                },
                area: self.area(at + z.origin as usize, at + z.size as usize),
                squads: self.word(at + z.squads as usize),
            }
        })
    }

    /// The structures the viewer may see, in store order.
    #[allow(clippy::cast_possible_truncation)] // packed fields
    pub fn structures(&self) -> impl Iterator<Item = StructureRecord> + '_ {
        let s = LAYOUT.structure;
        let start = self.structures_start();
        (0..self.count(LAYOUT.header.structure_count)).map(move |i| {
            let at = start + i * s.stride as usize;
            let info = self.word(at + s.info as usize);
            StructureRecord {
                structure: StructureRef {
                    index: self.word(at + s.index as usize),
                    version: self.word(at + s.version as usize),
                },
                def: info as u16,
                side: side_of((info >> 16) as u8),
                area: self.area(at + s.origin as usize, at + s.size as usize),
                charges: self.word(at + s.charges as usize),
            }
        })
    }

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
                wiring: ((state >> 1) & 0x7f) as u8,
                holder: side_of(((state >> 8) & 0xff) as u8),
                seated: (state >> 16) as u16,
            }
        })
    }

    /// The fog words (empty for `View::All`).
    pub fn fog(&self) -> Vec<u32> {
        let start = self.fog_start();
        (0..self.count(LAYOUT.header.fog_words))
            .map(|i| self.word(start + i * LAYOUT.fog.stride as usize))
            .collect()
    }
}
