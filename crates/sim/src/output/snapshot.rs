//! The packed snapshot (v17). The layout is defined **only here**; the client reads it from
//! `SnapshotLayout::CURRENT` (sent over by the worker), never from its own copy.
//!
//! Little-endian, every field 4-byte aligned, so the client can read it through typed-array
//! views without copying. Sections follow each other: header, agents, squads,
//! destructibles, zones, structures, sectors, abilities, strikes, effects, incoming, marks,
//! aircraft, assets, recruits, fog.
//!
//! | Section       | Record                                                             | Bytes |
//! |---------------|--------------------------------------------------------------------|-------|
//! | header        | version, tick, agent count, squad count, destructible count, viewer (0 defender, 1 attacker, 255 all), fog words, phase (0 prep, 1 assault), the viewer's Supplies (its budget, in prep; 0 for `All`), zone count, structure count, sector count, momentum × 255, waves arrived, waves in total, ticks to the next wave at the current momentum (`u32::MAX` when none is coming, or in prep) (u32); the intel (u32): kind bits 0–7 (0 quiet, 1 massing, 2 attacking), sector bits 8–23, armor bit 24, reserve committed bit 25; the intel's staging point x, y (f32); what the viewer earned in the assault (u32; 0 for `All`); ability count, strike count, effect count (u32); the objective (u32): outcome bits 0–7 (0 none, 1 won, 2 lost), reason bits 8–15 (the `WinReason`/`LossReason` index), the lost sector bits 16–31; ticks left on the objective's clock (u32; `u32::MAX` without an objective, in prep, or once resolved); phase 2 is resolved; incoming count, mark count, aircraft count, asset count (u32); what the viewer spent in the assault (u32; 0 for `All`); recruit count (u32) | 124 |
//! | agent         | `prev_x`, `prev_y`, x, y (f32); style (u32): side bits 0–7, visual state 8–11 (0 steady, 1 suppressed, 2 pinned, 3 routing), seated bit 12, its weapon's mount bits 13–14 (0 none, 1 setting up, 2 set up: a mortar), squad slot index 16–31; facing (u32): heading bits 0–15, bearing (where its weapon points: toward the target it's engaging, else the heading) 16–31, each a fraction of a full turn × 65536 | 24 |
//! | squad         | ref index, ref version (u32); info (u32): unit bits 0–15, side 16–23, status 24–31; strength (u32): alive bits 0–15, mean suppression × 255 bits 16–23, morale × 255 bits 24–31 (own squads; 0 for enemies); centroid x, y, target x, y (f32); post (u32): kind bits 0–7 (0 none, 1 zone, 2 building), the zone's ref index or the destructible's index bits 8–31 (own squads; 0 for enemies) | 36 |
//! | destructible  | state (u32): destroyed bit 0, the viewer's wiring × 127 / `wire.work` bits 1–7 (127 wired; 0 for buildings, `All`, and once destroyed), holder's side bits 8–15 (255 none), seated soldiers bits 16–31 | 4 |
//! | zone          | ref index, ref version (u32); origin (u32): x bits 0–15, y 16–31; size (u32): width bits 0–15, height 16–31 (cells); squads holding it (u32) | 20 |
//! | structure     | ref index, ref version (u32); info (u32): def bits 0–15, side 16–23; origin, size (as a zone's); mines left (u32); a line piece's ends and span (u32 ×3, 0 for a fixed shape); cells built, the next cell's progress × 65,535 (u32); the viewer's own asset (u32): ticks until ready bits 0–15 (capped), ammo left 16–23 (255 unlimited), asset bit 24 (0 for anything else); with several of the viewer's abilities cast from it, the soonest ready and the most ammo | 48 |
//! | sector        | state (u32), in map order: holder bits 0–7, capture × 255 bits 8–15, contested bit 16, supplied bit 17, forward bit 18 | 4 |
//! | ability       | the viewer's own, in mission order: def (u32); ticks until ready (u32, 0 when ready); availability (u32): bits 0–7 (0 ready, 1 reloading, 2 empty, 3 no asset), ready assets 8–15, assets standing 16–23; ammo left over its assets (u32, `u32::MAX` unlimited or without assets) | 16 |
//! | strike        | every strike, in every view: info (u32): side bits 0–7, def 8–23, has an origin bit 24; from x, y, to x, y (f32; a point has `to = from`, a line's end is computed); ticks to the first impact (u32, 0 once landing; a plane's counts its flight in); ticks to the end (u32); origin x, y (f32; its gun, station or air entry, `from` when overhead) | 36 |
//! | effect        | the viewer's own: info (u32): kind bits 0–7 (1 reveal), side 8–15; x, y, radius (f32); ticks to the end (u32) | 20 |
//! | incoming      | every impact landing within `INCOMING_TICKS`, for every strike, in strike then timeline order: the strike's index in the strike section (u32); x, y (f32); ticks until it lands (u32, ≥ 1) | 16 |
//! | mark          | every mark of the enemy commander's plan, effort by effort (plan M17): info (u32): kind bits 0–7 (1 massing, 2 attacking, 3 fixing, 4 bypassing, 5 sieging), sector bits 8–23, armor bit 24, reserve committed bit 25; x, y (f32): the staging point, or the firing line for fixing and a siege | 12 |
//! | aircraft      | the viewer's own and the enemy's its side tracks (plan M18; every one for `All`), in the order they took off: ref index, ref version (u32); info (u32): side bits 0–7, def 8–23, health × 255 24–31; x, y, heading (f32); fall (u32): 0 while it flies, else the ticks since it was shot down + 1 | 28 |
//! | asset         | the viewer's own standing assets, per ability of the viewer's cast from it (plan M20: each reloads apart), in structure then mission order: its index in the structure section, the ability's def, ticks until ready, ammo left (`u32::MAX` unlimited) (u32) | 16 |
//! | recruit       | per unit the player may buy in the assault, in the mission's order, in the player's own view (plan M24): the unit (u32), ticks until it may buy another (u32, 0: now), squads of it standing (u32) | 12 |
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
//! squad's is its centroid. Its post is the zone or building its order holds
//! (`HoldZone`, `Garrison`), derived from the order, not stored.
//!
//! Zones are the viewer's own only (all of them for `View::All`). Structures: the viewer's
//! own always; an enemy's only with a cell in sight, and an enemy minefield never. Only the
//! viewer's own assets carry their reload and ammo.
//!
//! Territory is public (plan M7, Decision 11): every view carries every sector's word, the
//! momentum and the wave clock. It says which sector the enemy is in, not where. So is the
//! intel (plan M8, Decision 12): the enemy commander's plan as its radio reports tell it,
//! the same in every view.
//!
//! Strikes are public (plan M9, Decision 9): every strike in flight is in every view from its
//! cast to its last beat, so the enemy's barrage is telegraphed even into the fog. Its origin
//! is public with it: the client draws an enemy shell only where it flies over ground the
//! viewer sees, so it comes out of the fog and the gun stays hidden. Effects
//! (reveals) and abilities are the viewer's own; `View::All` has every effect and no
//! abilities. The impacts landing in the next 1.5 s are public too (plan M11.3d, Decision
//! 8): derived when packing (`Strike::impacts_between`), so the client draws a shell
//! coming down onto the spot of its blast. The window is too short to act on.

mod layout;
mod pack;
mod read;

pub use layout::{
    AbilityLayout, AgentLayout, AircraftLayout, DestructibleLayout, EffectLayout, FogLayout,
    HeaderLayout, IncomingLayout, MarkLayout, RecruitLayout, SectorLayout, SnapshotLayout,
    SquadLayout, StrikeLayout, StructureLayout, ZoneLayout,
};

pub use pack::pack;
pub use read::{
    AbilityRecord, AgentRecord, DestructibleRecord, EffectRecord, IncomingRecord, RecruitRecord,
    SquadPost, SquadRecord, StrikeRecord, StructureRecord, ZoneRecord,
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

/// Whether a soldier's weapon is set up (a mortar): derived from its mount's ready tick when
/// packing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Mount {
    None = 0,
    SettingUp = 1,
    SetUp = 2,
}

impl Mount {
    pub fn from_code(code: u8) -> Option<Mount> {
        [Mount::None, Mount::SettingUp, Mount::SetUp]
            .into_iter()
            .find(|m| *m as u8 == code)
    }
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

/// How far ahead the snapshot lists incoming impacts: 30 ticks, 1.5 s.
pub const INCOMING_TICKS: u32 = 30;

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
