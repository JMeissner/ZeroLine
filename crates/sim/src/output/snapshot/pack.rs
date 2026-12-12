//! Packing a snapshot for one `View`: agents and squads in store order (only what the
//! viewer may see), destructibles in map order, the viewer's zones and the structures it
//! may see in store order, every sector in map order, the viewer's abilities in mission
//! order, every strike and the viewer's effects in store order, the incoming impacts, the
//! enemy commander's marks, then the viewer's fog.
//! Visual states and where a weapon points are derived here, never stored.

use slotmap::SecondaryMap;

use crate::abilities::{Abilities, Effects};
use crate::combat::Combat;
use crate::demolition::Charges;

mod abilities;
mod agents;
mod objective;
use crate::ai::{Intel, Mark, Reserve};
use crate::behavior::{SquadStatus, SquadSummary, Stances, objective};
use crate::content::Content;
use crate::core::clock::Tick;
use crate::core::grid::Cell;
use crate::core::ids::{SquadId, StructureId};
use crate::core::math::{Scalar, Vec2};
use crate::forces::{Forces, PerSide, Side, SquadOrder, SquadRef};
use crate::map::{CellArea, Footprint, Map, StructureRef};
use crate::mission::{Mission, Phase, Waves};
use crate::output::snapshot::{LAYOUT, NO_WAVE, Snapshot, View};
use crate::supplies::Supplies;
use crate::territory::{self, Territory};
use crate::vision::Vision;
use crate::zones::{self, ZoneRef, Zones};
use agents::{Held, Seen};

/// What a snapshot is packed from.
pub struct Sources<'a> {
    pub clock: Tick,
    pub forces: &'a Forces,
    pub summaries: &'a SecondaryMap<SquadId, SquadSummary>,
    pub stances: &'a Stances,
    pub map: &'a Map,
    pub vision: &'a Vision,
    pub content: &'a Content,
    pub home: &'a PerSide<Vec2>,
    pub zones: &'a Zones,
    pub phase: Phase,
    /// The player's side.
    pub player: Side,
    pub mission: &'a Mission,
    pub territory: &'a Territory,
    pub waves: Waves,
    /// The enemy commander's plan, as the defender knows it: its main mark, and every mark.
    pub intel: Intel,
    pub marks: Vec<Mark>,
    pub supplies: &'a Supplies,
    pub abilities: &'a Abilities,
    pub effects: &'a Effects,
    /// Each side's work on each bridge.
    pub charges: &'a Charges,
    /// Who each soldier aims at (for where a turret points).
    pub combat: &'a Combat,
    /// What flies (plan M18).
    pub air: &'a crate::air::Air,
}

#[allow(clippy::cast_possible_truncation)] // counts are far below u32::MAX
pub fn pack(src: &Sources<'_>, view: View) -> Snapshot {
    let destructibles = src.map.destructibles().len();
    let fog: &[u32] = match view {
        View::Side { side } => src.vision.fog(side).current.words(),
        View::All => &[],
    };
    let mut bytes = Vec::with_capacity(
        LAYOUT.header.bytes as usize
            + src.forces.agents.len() * LAYOUT.agent.stride as usize
            + src.forces.squads.len() * LAYOUT.squad.stride as usize
            + destructibles * LAYOUT.destructible.stride as usize
            + fog.len() * LAYOUT.fog.stride as usize,
    );
    let [stock, earned, spent] = supplies(src, view);
    let recruits = recruits(src, view);
    let waves = &src.mission.waves;
    let next_wave = src
        .waves
        .ticks_to_next(
            src.phase,
            src.mission,
            src.territory.momentum(),
            src.content,
        )
        .unwrap_or(NO_WAVE);
    // The header, with the agent, squad, zone and structure counts patched in once known.
    for v in [
        LAYOUT.version,
        src.clock.0,
        0,
        0,
        destructibles as u32,
        view.code(),
        fog.len() as u32,
        src.phase.code(),
        stock,
        0,
        0,
        src.map.sectors.len() as u32,
        unit_byte(src.territory.momentum()),
        src.waves.arrived(waves.len()) as u32,
        waves.len() as u32,
        next_wave,
    ] {
        word(&mut bytes, v);
    }
    let (intel, at) = intel_words(src.intel);
    word(&mut bytes, intel);
    float(&mut bytes, at.x);
    float(&mut bytes, at.y);
    let counts = abilities::Counts::of(src, view);
    for v in [
        earned,
        counts.abilities,
        counts.strikes,
        counts.effects,
        objective::objective_word(src.phase),
        objective::ticks_left(src),
        counts.incoming,
        src.marks.len() as u32,
        0,
        0,
        spent,
        recruits.len() as u32,
    ] {
        word(&mut bytes, v);
    }
    let agents = agents::agents(src, view, &mut bytes);
    let squads = squads(src, view, &agents.seen, &mut bytes);
    objective::buildings(src, view, &agents.held, &mut bytes);
    let zone_count = zone_records(src, view, &mut bytes);
    let structures = structure_records(src, view, &mut bytes);
    sectors(src, &mut bytes);
    abilities::sections(src, view, &mut bytes);
    marks(src, &mut bytes);
    let aircraft_count = aircraft(src, view, &mut bytes);
    let asset_count = abilities::asset_records(src, view, &structures, &mut bytes);
    for w in recruits.into_iter().flatten() {
        word(&mut bytes, w);
    }
    for &w in fog {
        word(&mut bytes, w);
    }

    let patch = |bytes: &mut Vec<u8>, at: u32, v: u32| {
        bytes[at as usize..at as usize + 4].copy_from_slice(&v.to_le_bytes());
    };
    patch(&mut bytes, LAYOUT.header.agent_count, agents.count);
    patch(&mut bytes, LAYOUT.header.squad_count, squads);
    patch(&mut bytes, LAYOUT.header.zone_count, zone_count);
    patch(
        &mut bytes,
        LAYOUT.header.structure_count,
        structures.len() as u32,
    );
    patch(&mut bytes, LAYOUT.header.aircraft_count, aircraft_count);
    patch(&mut bytes, LAYOUT.header.asset_count, asset_count);
    Snapshot { bytes }
}

/// What the viewer has, earned and spent (0 for `All`).
fn supplies(src: &Sources<'_>, view: View) -> [u32; 3] {
    let View::Side { side } = view else {
        return [0; 3];
    };
    let s = src.supplies;
    [s.stock(side), s.earned(side), s.spent(side)]
}

/// Per unit the player may buy in the assault, in the mission's order, for its own view: the
/// unit, the ticks until it may buy another, and its squads of it standing.
fn recruits(src: &Sources<'_>, view: View) -> Vec<[u32; 3]> {
    let side = src.player;
    if view != View::of(side) {
        return Vec::new();
    }
    let standing = |unit| {
        let own = src.forces.squads.iter().filter(|(_, s)| s.side == side);
        u32::try_from(own.filter(|(_, s)| s.unit == unit).count()).unwrap_or(u32::MAX)
    };
    src.mission
        .units
        .iter()
        .map(|&unit| {
            let wait = src.supplies.cooling(side, unit, src.content, src.clock);
            [u32::from(unit.0), wait.0, standing(unit)]
        })
        .collect()
}

/// Every mark of the enemy commander's plan (plan M17), in every view.
fn marks(src: &Sources<'_>, bytes: &mut Vec<u8>) {
    for m in &src.marks {
        word(
            bytes,
            m.kind.code()
                | (u32::from(m.sector.0) << 8)
                | (u32::from(m.armor) << 24)
                | (u32::from(m.reserve == Reserve::Committed) << 25),
        );
        float(bytes, m.at.x);
        float(bytes, m.at.y);
    }
}

/// The aircraft the viewer knows of (plan M18): its side's own and the enemy's it tracks
/// (every one for `All`), in the order they took off. Returns how many.
#[allow(clippy::cast_possible_truncation)] // a handful of aircraft
fn aircraft(src: &Sources<'_>, view: View, bytes: &mut Vec<u8>) -> u32 {
    let mut n = 0;
    for (id, a) in src.air.iter() {
        let known = match view {
            View::All => true,
            View::Side { side } => src.vision.knows_aircraft(side, a.side, id),
        };
        if !known {
            continue;
        }
        let (index, version) = crate::core::ids::key_parts(id);
        let fall = a
            .crashes_at(src.content)
            .map_or(0, |at| src.clock.0 + src.content.air().fall.0 + 1 - at.0);
        word(bytes, index);
        word(bytes, version);
        word(
            bytes,
            u32::from(a.side as u8)
                | (u32::from(a.def.0) << 8)
                | (unit_byte(a.health_share(src.content)) << 24),
        );
        float(bytes, a.pos.x);
        float(bytes, a.pos.y);
        float(bytes, a.heading);
        word(bytes, fall);
        n += 1;
    }
    n
}

/// The intel word and its point (the staging point; the origin when quiet).
fn intel_words(intel: Intel) -> (u32, Vec2) {
    match intel {
        Intel::Quiet => (0, Vec2::ZERO),
        Intel::Massing { sector, at, armor } => (
            1 | (u32::from(sector.0) << 8) | (u32::from(armor) << 24),
            at,
        ),
        Intel::Attacking {
            sector,
            from,
            reserve,
        } => (
            2 | (u32::from(sector.0) << 8) | (u32::from(reserve == Reserve::Committed) << 25),
            from,
        ),
    }
}

/// 0–1 as 0–255.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped to 0–255
fn unit_byte(v: Scalar) -> u32 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32
}

/// Each sector's state word, the same for every view.
fn sectors(src: &Sources<'_>, bytes: &mut Vec<u8>) {
    let t = src.territory;
    let supplied = t.supplied(src.map);
    let forward = territory::forward(t, &supplied, src.content, src.clock);
    for (id, _) in src.map.sectors.iter() {
        let c = t.control(id);
        let i = id.index();
        word(
            bytes,
            u32::from(c.holder as u8)
                | (unit_byte(c.capture) << 8)
                | (u32::from(t.contested(id)) << 16)
                | (u32::from(supplied[i]) << 17)
                | (u32::from(forward[i]) << 18),
        );
    }
}

/// A cell area's origin and size words.
fn area_words(bytes: &mut Vec<u8>, a: CellArea) {
    word(bytes, (a.x & 0xffff) | (a.y << 16));
    word(bytes, (a.width & 0xffff) | (a.height << 16));
}

/// The viewer's zones (every zone for `View::All`), with how many squads hold each.
fn zone_records(src: &Sources<'_>, view: View, bytes: &mut Vec<u8>) -> u32 {
    let mut count = 0;
    for (id, holders) in zones::holder_counts(src.zones, &src.forces.squads) {
        let zone = src.zones.get(id).expect("a live zone");
        if matches!(view, View::Side { side } if side != zone.side) {
            continue;
        }
        let r = ZoneRef::of(id);
        word(bytes, r.index);
        word(bytes, r.version);
        area_words(bytes, zone.area);
        word(bytes, holders);
        count += 1;
    }
    count
}

/// The structures the viewer may see: its own; an enemy's with a cell in sight, unless
/// it's a minefield.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // progress is 0–1, scaled
fn structure_records(src: &Sources<'_>, view: View, bytes: &mut Vec<u8>) -> Vec<StructureId> {
    let mut written = Vec::new();
    for (id, s) in src.map.structures().iter() {
        let visible = match view {
            View::All => true,
            View::Side { side } if side == s.side => true,
            View::Side { side } => {
                src.content.structure(s.def).mines().is_none()
                    && s.footprint
                        .cells()
                        .into_iter()
                        .any(|c| src.vision.sees(side, src.map.cell_center(c)))
            }
        };
        if !visible {
            continue;
        }
        let r = StructureRef::of(id);
        word(bytes, r.index);
        word(bytes, r.version);
        word(bytes, u32::from(s.def.0) | (u32::from(s.side as u8) << 16));
        let b = s.footprint.bounds();
        let area = CellArea {
            x: b.min.x,
            y: b.min.y,
            width: b.max.x - b.min.x + 1,
            height: b.max.y - b.min.y + 1,
        };
        area_words(bytes, area);
        word(bytes, s.charges());
        let cell = |c: Cell| (c.x & 0xffff) | (c.y << 16);
        let (from, to, span) = match s.footprint {
            Footprint::Rect(_) => (0, 0, 0),
            Footprint::Line {
                from,
                to,
                first,
                last,
            } => (
                cell(from),
                cell(to),
                u32::from(first) | (u32::from(last) << 16),
            ),
        };
        word(bytes, from);
        word(bytes, to);
        word(bytes, span);
        let kind = src.content.structure(s.def);
        word(
            bytes,
            u32::try_from(s.built(kind)).expect("structures are small"),
        );
        // At most 65,535: a cell done is the next one's 0.
        word(bytes, (s.cell_progress(kind) * 65_535.0) as u32);
        word(bytes, abilities::asset_word(src, view, id));
        written.push(id);
    }
    written
}

pub(super) fn word(bytes: &mut Vec<u8>, v: u32) {
    bytes.extend_from_slice(&v.to_le_bytes());
}

pub(super) fn float(bytes: &mut Vec<u8>, v: f32) {
    bytes.extend_from_slice(&v.to_le_bytes());
}

/// One record per squad with a visible member. Returns how many.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
#[allow(clippy::cast_sign_loss)] // morale is 0–1; counts are small
fn squads(
    src: &Sources<'_>,
    view: View,
    seen: &SecondaryMap<SquadId, Seen>,
    bytes: &mut Vec<u8>,
) -> u32 {
    let mut count = 0u32;
    for (id, squad) in src.forces.squads.iter() {
        let Some(s) = seen.get(id).copied() else {
            continue; // nothing of it is visible
        };
        let own = match view {
            View::All => true,
            View::Side { side } => squad.side == side,
        };
        let visible_centroid = s.sum / s.count as Scalar;
        let summary = src.summaries.get(id).copied();
        let (centroid, status, target, morale, post) = if own {
            let centroid = summary.map_or(visible_centroid, |x| x.centroid);
            let status = summary.map_or(SquadStatus::Holding, |x| x.status);
            let target = objective(squad, src.home, src.zones, src.map, src.content)
                .map_or(centroid, |d| d.point);
            let morale = (squad.morale.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
            (centroid, status, target, morale, post_word(squad.order))
        } else {
            // A running or pinned squad can be seen from across the field; orders can't.
            let status = if squad.state.routed() {
                SquadStatus::Routed
            } else if summary.is_some_and(|x| x.pinned) {
                SquadStatus::Pinned
            } else {
                SquadStatus::Unknown
            };
            (visible_centroid, status, visible_centroid, 0, 0)
        };
        count += 1;
        let info = u32::from(squad.unit.0)
            | (u32::from(squad.side as u8) << 16)
            | (u32::from(status as u8) << 24);
        let r = SquadRef::of(id);
        let suppression = (s.suppression / s.count as Scalar * 255.0 + 0.5) as u32;
        let strength = s.count.min(0xffff) | (suppression.min(255) << 16) | (morale.min(255) << 24);
        for w in [r.index, r.version, info, strength] {
            word(bytes, w);
        }
        for p in [centroid, target] {
            float(bytes, p.x);
            float(bytes, p.y);
        }
        word(bytes, post);
    }
    count
}

/// An own squad's post word, from its order: kind bits 0–7 (0 none, 1 zone, 2 building),
/// the zone's ref index or the destructible's index bits 8–31.
fn post_word(order: SquadOrder) -> u32 {
    match order {
        SquadOrder::HoldZone { zone, .. } => 1 | (zone.index << 8),
        SquadOrder::Garrison { building } => 2 | (u32::from(building.0) << 8),
        SquadOrder::Hold
        | SquadOrder::MoveTo { .. }
        | SquadOrder::Assault { .. }
        | SquadOrder::Wire { .. }
        | SquadOrder::Construct { .. }
        | SquadOrder::Emplaced { .. } => 0,
    }
}
