//! Where each field of a packed snapshot sits, in bytes: the layout table in `snapshot.rs`
//! as offsets. The client reads it from `SnapshotLayout::CURRENT`.

use serde::Serialize;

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
    pub incoming: IncomingLayout,
    pub mark: MarkLayout,
    pub aircraft: AircraftLayout,
    pub asset: AssetLayout,
    pub recruit: RecruitLayout,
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
    pub supplies: u32,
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
    pub supplies_earned: u32,
    pub ability_count: u32,
    pub strike_count: u32,
    pub effect_count: u32,
    pub objective: u32,
    pub ticks_left: u32,
    pub incoming_count: u32,
    pub mark_count: u32,
    pub aircraft_count: u32,
    pub asset_count: u32,
    pub supplies_spent: u32,
    pub recruit_count: u32,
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
    pub post: u32,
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
    /// The cells it covers, as the smallest rectangle around them.
    pub origin: u32,
    pub size: u32,
    pub charges: u32,
    /// A line piece: the whole line's ends (`x | y << 16`) and the run of its cells the
    /// piece holds (`first | last << 16`). 0 for a fixed shape.
    pub from: u32,
    pub to: u32,
    pub span: u32,
    /// How many of its cells stand: all, but fewer on a site engineers are building.
    pub built: u32,
    /// How far the work on a site's next cell has come, in 65,536ths (0 for the rest).
    pub progress: u32,
    /// The viewer's own standing asset (plan M15): ticks until it's ready bits 0–15
    /// (capped), ammo left bits 16–23 (255: unlimited), asset bit 24. 0 for anything else.
    /// With several of the viewer's abilities cast from it, the soonest ready of them and the
    /// most ammo left; each one's own is in the asset section (plan M20).
    pub asset: u32,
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
    /// Availability bits 0–7 (0 ready, 1 reloading, 2 empty, 3 no asset), ready assets
    /// bits 8–15, assets standing bits 16–23 (both 0 without assets).
    pub availability: u32,
    /// Ammo left over its standing assets (`u32::MAX`: unlimited, or no assets).
    pub ammo: u32,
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
    /// Where it comes from (plan M15): its asset or air entry; `from` when overhead (info
    /// bit 24 clear).
    pub origin_x: u32,
    pub origin_y: u32,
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

/// Offsets within one incoming impact record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct IncomingLayout {
    pub stride: u32,
    pub strike: u32,
    pub x: u32,
    pub y: u32,
    pub ticks: u32,
}

/// Offsets within one mark of the enemy commander's plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct MarkLayout {
    pub stride: u32,
    pub info: u32,
    pub x: u32,
    pub y: u32,
}

/// Offsets within one aircraft record (plan M18).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AircraftLayout {
    pub stride: u32,
    pub index: u32,
    pub version: u32,
    /// Side bits 0–7, def bits 8–23, health × 255 bits 24–31.
    pub info: u32,
    pub x: u32,
    pub y: u32,
    /// rad.
    pub heading: u32,
    /// 0 while it flies; once shot down, the ticks it has fallen + 1.
    pub fall: u32,
}

/// Offsets within one asset record (plan M20): one of the viewer's own standing assets, for
/// one of its abilities cast from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AssetLayout {
    pub stride: u32,
    /// Its index in the structure section.
    pub structure: u32,
    /// The ability's index in the catalog.
    pub def: u32,
    /// Ticks until it may cast the ability again (0: now).
    pub ready: u32,
    /// Casts of it left (`u32::MAX`: unlimited).
    pub ammo: u32,
}

/// Offsets within one recruit record (plan M24): a unit the player may buy in the assault.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct RecruitLayout {
    pub stride: u32,
    /// The unit's index in the catalog.
    pub unit: u32,
    /// Ticks until it may be bought again (0: now).
    pub ready: u32,
    /// Squads of it the player has standing.
    pub standing: u32,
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
        version: 17,
        header: HeaderLayout {
            bytes: 124,
            version: 0,
            tick: 4,
            agent_count: 8,
            squad_count: 12,
            destructible_count: 16,
            viewer: 20,
            fog_words: 24,
            phase: 28,
            supplies: 32,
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
            supplies_earned: 76,
            ability_count: 80,
            strike_count: 84,
            effect_count: 88,
            objective: 92,
            ticks_left: 96,
            incoming_count: 100,
            mark_count: 104,
            aircraft_count: 108,
            asset_count: 112,
            supplies_spent: 116,
            recruit_count: 120,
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
            stride: 36,
            index: 0,
            version: 4,
            info: 8,
            strength: 12,
            centroid_x: 16,
            centroid_y: 20,
            target_x: 24,
            target_y: 28,
            post: 32,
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
            stride: 48,
            index: 0,
            version: 4,
            info: 8,
            origin: 12,
            size: 16,
            charges: 20,
            from: 24,
            to: 28,
            span: 32,
            built: 36,
            progress: 40,
            asset: 44,
        },
        sector: SectorLayout {
            stride: 4,
            state: 0,
        },
        ability: AbilityLayout {
            stride: 16,
            def: 0,
            ready: 4,
            availability: 8,
            ammo: 12,
        },
        strike: StrikeLayout {
            stride: 36,
            info: 0,
            from_x: 4,
            from_y: 8,
            to_x: 12,
            to_y: 16,
            first: 20,
            end: 24,
            origin_x: 28,
            origin_y: 32,
        },
        effect: EffectLayout {
            stride: 20,
            info: 0,
            x: 4,
            y: 8,
            radius: 12,
            end: 16,
        },
        incoming: IncomingLayout {
            stride: 16,
            strike: 0,
            x: 4,
            y: 8,
            ticks: 12,
        },
        mark: MarkLayout {
            stride: 12,
            info: 0,
            x: 4,
            y: 8,
        },
        aircraft: AircraftLayout {
            stride: 28,
            index: 0,
            version: 4,
            info: 8,
            x: 12,
            y: 16,
            heading: 20,
            fall: 24,
        },
        asset: AssetLayout {
            stride: 16,
            structure: 0,
            def: 4,
            ready: 8,
            ammo: 12,
        },
        recruit: RecruitLayout {
            stride: 12,
            unit: 0,
            ready: 4,
            standing: 8,
        },
        fog: FogLayout { stride: 4 },
    };
}
