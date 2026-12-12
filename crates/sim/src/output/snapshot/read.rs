//! Reading a packed snapshot back: for tests, the harness and the bench. The client reads
//! it in TypeScript (`client/src/bridge/snapshot.ts`), from the same layout.

use crate::core::grid::Cell;
use crate::core::math::vec2;
use crate::forces::Side;
use crate::map::{CellArea, Footprint, StructureRef};
use crate::mission::Phase;
use crate::objectives::{LossReason, Outcome, WinReason};
use crate::output::snapshot::{LAYOUT, Snapshot, View, side_of};
use crate::zones::ZoneRef;

mod abilities;
mod forces;

pub use abilities::{AbilityRecord, EffectRecord, IncomingRecord, StrikeRecord};
pub use forces::{AgentRecord, SquadPost, SquadRecord};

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

/// One asset record (plan M20).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssetRecord {
    /// Its index in the structure section.
    pub structure: u32,
    pub def: u16,
    pub ready: u32,
    pub ammo: u32,
}

/// One unit the player may buy in the assault (plan M24), read back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecruitRecord {
    /// Index into the catalog's units.
    pub unit: u16,
    /// Ticks until it may be bought again (0: now).
    pub ready: u32,
    /// Squads of it standing.
    pub standing: u32,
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
    /// The smallest rectangle around its cells.
    pub area: CellArea,
    pub charges: u32,
    /// The cells it stands on, as the sim has them.
    pub footprint: Footprint,
    /// How many of them stand (fewer on a site).
    pub built: u32,
    /// How far the work on a site's next cell has come, in 65,536ths.
    pub progress: u32,
    /// The viewer's own asset: ticks until ready and ammo left (255: unlimited); none for
    /// anything else.
    pub asset: Option<(u32, u8)>,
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

    fn marks_start(&self) -> usize {
        self.incoming_start()
            + self.count(LAYOUT.header.incoming_count) * LAYOUT.incoming.stride as usize
    }

    fn aircraft_start(&self) -> usize {
        self.marks_start() + self.count(LAYOUT.header.mark_count) * LAYOUT.mark.stride as usize
    }

    fn assets_start(&self) -> usize {
        self.aircraft_start()
            + self.count(LAYOUT.header.aircraft_count) * LAYOUT.aircraft.stride as usize
    }

    fn recruits_start(&self) -> usize {
        self.assets_start() + self.count(LAYOUT.header.asset_count) * LAYOUT.asset.stride as usize
    }

    fn fog_start(&self) -> usize {
        self.recruits_start()
            + self.count(LAYOUT.header.recruit_count) * LAYOUT.recruit.stride as usize
    }

    /// The units the player may buy in the assault, in the mission's order (its own view).
    #[allow(clippy::cast_possible_truncation)] // packed fields
    pub fn recruits(&self) -> impl Iterator<Item = RecruitRecord> + '_ {
        let r = LAYOUT.recruit;
        let start = self.recruits_start();
        (0..self.count(LAYOUT.header.recruit_count)).map(move |i| {
            let at = start + i * r.stride as usize;
            RecruitRecord {
                unit: self.word(at + r.unit as usize) as u16,
                ready: self.word(at + r.ready as usize),
                standing: self.word(at + r.standing as usize),
            }
        })
    }

    /// The viewer's own standing assets, per ability of its cast from them (plan M20): the
    /// structure's index in the structure section, the ability, ticks until ready and casts
    /// left (`u32::MAX`: unlimited).
    #[allow(clippy::cast_possible_truncation)] // packed fields
    pub fn assets(&self) -> impl Iterator<Item = AssetRecord> + '_ {
        let r = LAYOUT.asset;
        let start = self.assets_start();
        (0..self.count(LAYOUT.header.asset_count)).map(move |i| {
            let at = start + i * r.stride as usize;
            AssetRecord {
                structure: self.word(at + r.structure as usize),
                def: self.word(at + r.def as usize) as u16,
                ready: self.word(at + r.ready as usize),
                ammo: self.word(at + r.ammo as usize),
            }
        })
    }

    /// Every mark of the enemy commander's plan: its kind code (1 massing, 2 attacking, 3
    /// fixing, 4 bypassing, 5 sieging), sector, armor, reserve committed, and point.
    #[allow(clippy::cast_possible_truncation)] // packed fields
    pub fn marks(
        &self,
    ) -> impl Iterator<
        Item = (
            u8,
            crate::core::ids::SectorId,
            bool,
            bool,
            crate::core::math::Vec2,
        ),
    > + '_ {
        let r = LAYOUT.mark;
        let start = self.marks_start();
        (0..self.count(LAYOUT.header.mark_count)).map(move |i| {
            let at = start + i * r.stride as usize;
            let info = self.word(at + r.info as usize);
            (
                info as u8,
                crate::core::ids::SectorId((info >> 8) as u16),
                info & (1 << 24) != 0,
                info & (1 << 25) != 0,
                vec2(self.float(at + r.x as usize), self.float(at + r.y as usize)),
            )
        })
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
                    LossReason::CommandPost,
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

    /// What the viewer has left to buy with: its budget in prep, then its Supplies.
    pub fn supplies(&self) -> u32 {
        self.word(LAYOUT.header.supplies as usize)
    }

    /// What the viewer earned and spent in the assault.
    pub fn earned_and_spent(&self) -> (u32, u32) {
        (
            self.word(LAYOUT.header.supplies_earned as usize),
            self.word(LAYOUT.header.supplies_spent as usize),
        )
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
                built: self.word(at + s.built as usize),
                progress: self.word(at + s.progress as usize),
                asset: {
                    let w = self.word(at + s.asset as usize);
                    (w & (1 << 24) != 0).then_some((w & 0xffff, (w >> 16) as u8))
                },
                footprint: {
                    let cell = |w: u32| Cell {
                        x: w & 0xffff,
                        y: w >> 16,
                    };
                    let (from, to) = (
                        cell(self.word(at + s.from as usize)),
                        cell(self.word(at + s.to as usize)),
                    );
                    let span = self.word(at + s.span as usize);
                    // A line is at least 2 cells long, so its ends never both sit at 0.
                    if from == to {
                        let a = self.area(at + s.origin as usize, at + s.size as usize);
                        Footprint::Rect(crate::map::cell_rect(a))
                    } else {
                        Footprint::Line {
                            from,
                            to,
                            first: (span & 0xffff) as u16,
                            last: (span >> 16) as u16,
                        }
                    }
                },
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
