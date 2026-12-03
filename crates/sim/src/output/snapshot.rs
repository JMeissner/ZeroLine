//! The packed snapshot (v10). The layout is defined **only here**; the client reads it from
//! `SnapshotLayout::CURRENT` (sent over by the worker), never from its own copy.
//!
//! Little-endian, every field 4-byte aligned, so the client can read it through typed-array
//! views without copying. Sections follow each other: header, agents, squads,
//! destructibles, zones, structures, sectors, abilities, strikes, effects, fog.
//!
//! | Section       | Record                                                             | Bytes |
//! |---------------|--------------------------------------------------------------------|-------|
//! | header        | version, tick, agent count, squad count, destructible count, viewer (0 defender, 1 attacker, 255 all), fog words, phase (0 prep, 1 assault), the viewer's budget (0 for `All` and a side without one), zone count, structure count, sector count, momentum × 255, waves arrived, waves in total, ticks to the next wave at the current momentum (`u32::MAX` when none is coming, or in prep) (u32); the intel (u32): kind bits 0–7 (0 quiet, 1 massing, 2 attacking), sector bits 8–23, armor bit 24, reserve committed bit 25; the intel's staging point x, y (f32); the viewer's command points (u32): points bits 0–7, max 8–15, progress toward the next × 255 16–23 (0 for `All`); ability count, strike count, effect count (u32); the objective (u32): outcome bits 0–7 (0 none, 1 won, 2 lost), reason bits 8–15 (the `WinReason`/`LossReason` index), the lost sector bits 16–31; ticks left on the objective's clock (u32; `u32::MAX` without an objective, in prep, or once resolved); phase 2 is resolved | 100 |
//! | agent         | `prev_x`, `prev_y`, x, y (f32); style (u32): side bits 0–7, visual state 8–11 (0 steady, 1 suppressed, 2 pinned, 3 routing), seated bit 12, squad slot index 16–31; facing (u32): heading bits 0–15, bearing (where its weapon points: toward the target it's engaging, else the heading) 16–31, each a fraction of a full turn × 65536 | 24 |
//! | squad         | ref index, ref version (u32); info (u32): unit bits 0–15, side 16–23, status 24–31; strength (u32): alive bits 0–15, mean suppression × 255 bits 16–23, morale × 255 bits 24–31 (own squads; 0 for enemies); centroid x, y, target x, y (f32) | 32 |
//! | destructible  | state (u32): destroyed bit 0, the viewer's wiring × 127 / `wire.work` bits 1–7 (127 wired; 0 for buildings, `All`, and once destroyed), holder's side bits 8–15 (255 none), seated soldiers bits 16–31 | 4 |
//! | zone          | ref index, ref version (u32); origin (u32): x bits 0–15, y 16–31; size (u32): width bits 0–15, height 16–31 (cells); squads holding it (u32) | 20 |
//! | structure     | ref index, ref version (u32); info (u32): def bits 0–15, side 16–23; origin, size (as a zone's); mines left (u32) | 24 |
//! | sector        | state (u32), in map order: holder bits 0–7, capture × 255 bits 8–15, contested bit 16, supplied bit 17, forward bit 18 | 4 |
//! | ability       | the viewer's own, in mission order: def (u32); ticks until ready (u32, 0 when ready) | 8 |
//! | strike        | every strike, in every view: info (u32): side bits 0–7, def 8–23; from x, y, to x, y (f32; a point has `to = from`, a line's end is computed); ticks to the first impact (u32, 0 once landing); ticks to the end (u32) | 28 |
//! | effect        | the viewer's own: info (u32): kind bits 0–7 (1 reveal), side 8–15; x, y, radius (f32); ticks to the end (u32) | 20 |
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
//! its building, its zone's middle, or the rally point when it falls back); a holding
//! squad's is its centroid.
//!
//! Zones are the viewer's own only (all of them for `View::All`). Structures: the viewer's
//! own always; an enemy's only with a cell in sight, and an enemy minefield never.
//!
//! Territory is public (plan M7, Decision 11): every view carries every sector's word, the
//! momentum and the wave clock. It says which sector the enemy is in, not where. So is the
//! intel (plan M8, Decision 12): the enemy commander's plan as its radio reports tell it,
//! the same in every view.
//!
//! Strikes are public (plan M9, Decision 9): every strike in flight is in every view from its
//! cast to its last beat, so the enemy's barrage is telegraphed even into the fog. Effects
//! (reveals) and abilities are the viewer's own; `View::All` has every effect and no
//! abilities.

mod pack;
mod read;

pub use pack::pack;
pub use read::{
    AbilityRecord, AgentRecord, CommandRecord, DestructibleRecord, EffectRecord, SquadRecord,
    StrikeRecord, StructureRecord, ZoneRecord,
};

use serde::{Deserialize, Serialize};

use crate::forces::Side;

pub use pack::Sources;
pub use read::SectorRecord;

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

/// The next-wave header value when no wave is coming.
pub const NO_WAVE: u32 = u32::MAX;

/// The objective clock's header value without a clock running.
pub const NO_CLOCK: u32 = u32::MAX;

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
    pub zone: ZoneLayout,
    pub structure: StructureLayout,
    pub sector: SectorLayout,
    pub ability: AbilityLayout,
    pub strike: StrikeLayout,
    pub effect: EffectLayout,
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
    pub phase: u32,
    pub budget: u32,
    pub zone_count: u32,
    pub structure_count: u32,
    pub sector_count: u32,
    pub momentum: u32,
    pub waves_arrived: u32,
    pub waves_total: u32,
    pub next_wave: u32,
    pub intel: u32,
    pub intel_x: u32,
    pub intel_y: u32,
    pub command: u32,
    pub ability_count: u32,
    pub strike_count: u32,
    pub effect_count: u32,
    pub objective: u32,
    pub ticks_left: u32,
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
    pub facing: u32,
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

/// Offsets within one zone record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct ZoneLayout {
    pub stride: u32,
    pub index: u32,
    pub version: u32,
    pub origin: u32,
    pub size: u32,
    pub squads: u32,
}

/// Offsets within one structure record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct StructureLayout {
    pub stride: u32,
    pub index: u32,
    pub version: u32,
    pub info: u32,
    pub origin: u32,
    pub size: u32,
    pub charges: u32,
}

/// Offsets within one sector record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct SectorLayout {
    pub stride: u32,
    pub state: u32,
}

/// Offsets within one ability record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AbilityLayout {
    pub stride: u32,
    pub def: u32,
    pub ready: u32,
}

/// Offsets within one strike record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct StrikeLayout {
    pub stride: u32,
    pub info: u32,
    pub from_x: u32,
    pub from_y: u32,
    pub to_x: u32,
    pub to_y: u32,
    pub first: u32,
    pub end: u32,
}

/// Offsets within one effect record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct EffectLayout {
    pub stride: u32,
    pub info: u32,
    pub x: u32,
    pub y: u32,
    pub radius: u32,
    pub end: u32,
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
        version: 10,
        header: HeaderLayout {
            bytes: 100,
            version: 0,
            tick: 4,
            agent_count: 8,
            squad_count: 12,
            destructible_count: 16,
            viewer: 20,
            fog_words: 24,
            phase: 28,
            budget: 32,
            zone_count: 36,
            structure_count: 40,
            sector_count: 44,
            momentum: 48,
            waves_arrived: 52,
            waves_total: 56,
            next_wave: 60,
            intel: 64,
            intel_x: 68,
            intel_y: 72,
            command: 76,
            ability_count: 80,
            strike_count: 84,
            effect_count: 88,
            objective: 92,
            ticks_left: 96,
        },
        agent: AgentLayout {
            stride: 24,
            prev_x: 0,
            prev_y: 4,
            x: 8,
            y: 12,
            style: 16,
            facing: 20,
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
        zone: ZoneLayout {
            stride: 20,
            index: 0,
            version: 4,
            origin: 8,
            size: 12,
            squads: 16,
        },
        structure: StructureLayout {
            stride: 24,
            index: 0,
            version: 4,
            info: 8,
            origin: 12,
            size: 16,
            charges: 20,
        },
        sector: SectorLayout {
            stride: 4,
            state: 0,
        },
        ability: AbilityLayout {
            stride: 8,
            def: 0,
            ready: 4,
        },
        strike: StrikeLayout {
            stride: 28,
            info: 0,
            from_x: 4,
            from_y: 8,
            to_x: 12,
            to_y: 16,
            first: 20,
            end: 24,
        },
        effect: EffectLayout {
            stride: 20,
            info: 0,
            x: 4,
            y: 8,
            radius: 12,
            end: 16,
        },
        fog: FogLayout { stride: 4 },
    };
}

/// A packed, read-only picture of the world after a tick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    bytes: Vec<u8>,
}

const LAYOUT: SnapshotLayout = SnapshotLayout::CURRENT;

/// The side a packed side byte stands for.
pub fn side_of(code: u8) -> Option<Side> {
    [Side::Defender, Side::Attacker]
        .into_iter()
        .find(|s| *s as u8 == code)
}
