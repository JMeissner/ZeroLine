//! Packing a snapshot for one `View`: agents and squads in store order (only what the
//! viewer may see), destructibles in map order, the viewer's zones and the structures it
//! may see in store order, every sector in map order, the viewer's abilities in mission
//! order, every strike and the viewer's effects in store order, then the viewer's fog.
//! Visual states are derived here, never stored.

use slotmap::SecondaryMap;

use crate::abilities::{Abilities, Effects};

mod abilities;
use crate::ai::{Intel, Reserve};
use crate::behavior::{SquadStatus, SquadSummary, Stance, Stances, objective};
use crate::content::Content;
use crate::core::clock::Tick;
use crate::core::ids::SquadId;
use crate::core::math::{Scalar, Vec2};
use crate::economy::Economy;
use crate::forces::{Agent, Forces, PerSide, Side, Squad, SquadRef};
use crate::map::{CellArea, DestructibleState, Map, StructureRef};
use crate::mission::{Mission, Phase, Waves};
use crate::output::snapshot::{LAYOUT, NO_SIDE, NO_WAVE, Snapshot, View, Visual};
use crate::territory::{self, Territory};
use crate::vision::Vision;
use crate::zones::{self, ZoneRef, Zones};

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
    /// The player's side, and its budget left.
    pub player: Side,
    pub budget: u32,
    pub mission: &'a Mission,
    pub territory: &'a Territory,
    pub waves: Waves,
    /// The enemy commander's plan, as the defender knows it.
    pub intel: Intel,
    pub economy: &'a Economy,
    pub abilities: &'a Abilities,
    pub effects: &'a Effects,
}

/// What the viewer sees of one squad.
#[derive(Clone, Copy, Default)]
struct Seen {
    count: u32,
    sum: Vec2,
    suppression: Scalar,
}

/// Who sits in one building, as the viewer sees it.
#[derive(Clone, Copy, Default)]
struct Held {
    side: Option<Side>,
    all: u32,
    visible: u32,
}

/// What the agent section found, for the squad and destructible sections.
struct Agents {
    count: u32,
    seen: SecondaryMap<SquadId, Seen>,
    held: Vec<Held>,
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
    let budget = match view {
        View::Side { side } if side == src.player => src.budget,
        View::Side { .. } | View::All => 0,
    };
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
        budget,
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
        abilities::command_word(src, view),
        counts.abilities,
        counts.strikes,
        counts.effects,
    ] {
        word(&mut bytes, v);
    }
    let agents = agents(src, view, &mut bytes);
    let squads = squads(src, view, &agents.seen, &mut bytes);
    buildings(src.map, view, &agents.held, &mut bytes);
    let zone_count = zone_records(src, view, &mut bytes);
    let structure_count = structure_records(src, view, &mut bytes);
    sectors(src, &mut bytes);
    abilities::sections(src, view, &mut bytes);
    for &w in fog {
        word(&mut bytes, w);
    }

    let patch = |bytes: &mut Vec<u8>, at: u32, v: u32| {
        bytes[at as usize..at as usize + 4].copy_from_slice(&v.to_le_bytes());
    };
    patch(&mut bytes, LAYOUT.header.agent_count, agents.count);
    patch(&mut bytes, LAYOUT.header.squad_count, squads);
    patch(&mut bytes, LAYOUT.header.zone_count, zone_count);
    patch(&mut bytes, LAYOUT.header.structure_count, structure_count);
    Snapshot { bytes }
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
fn structure_records(src: &Sources<'_>, view: View, bytes: &mut Vec<u8>) -> u32 {
    let mut count = 0;
    for (id, s) in src.map.structures().iter() {
        let visible = match view {
            View::All => true,
            View::Side { side } if side == s.side => true,
            View::Side { side } => {
                src.content.structure(s.def).mines().is_none()
                    && crate::map::structures::cells(s.area)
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
        let area = CellArea {
            x: s.area.min.x,
            y: s.area.min.y,
            width: s.area.max.x - s.area.min.x + 1,
            height: s.area.max.y - s.area.min.y + 1,
        };
        area_words(bytes, area);
        word(bytes, s.charges());
        count += 1;
    }
    count
}

fn word(bytes: &mut Vec<u8>, v: u32) {
    bytes.extend_from_slice(&v.to_le_bytes());
}

fn float(bytes: &mut Vec<u8>, v: f32) {
    bytes.extend_from_slice(&v.to_le_bytes());
}

/// The agent records the viewer may see; and, from every agent, what's seen of each squad
/// and who sits in each building.
fn agents(src: &Sources<'_>, view: View, bytes: &mut Vec<u8>) -> Agents {
    let forces = src.forces;
    let mut out = Agents {
        count: 0,
        seen: SecondaryMap::new(),
        held: vec![Held::default(); src.map.destructibles().len()],
    };
    for (id, agent) in forces.agents.iter() {
        let Some(squad) = forces.squads.get(agent.squad) else {
            continue;
        };
        let visible = match view {
            View::All => true,
            View::Side { side } => squad.side == side || src.vision.sees(side, agent.pos),
        };
        let stance = src.stances.get(id);
        if let Stance::Seated { building, .. } = stance
            && let Some(h) = out.held.get_mut(building.index())
        {
            h.side = Some(squad.side);
            h.all += 1;
            h.visible += u32::from(visible);
        }
        if !visible {
            continue;
        }
        out.count += 1;
        for v in [agent.prev_pos.x, agent.prev_pos.y, agent.pos.x, agent.pos.y] {
            float(bytes, v);
        }
        let seated = matches!(stance, Stance::Seated { .. });
        word(bytes, style(agent, squad, seated, src.content));
        let Some(s) = out.seen.entry(agent.squad) else {
            continue;
        };
        let s = s.or_insert_with(Seen::default);
        s.count += 1;
        s.sum += agent.pos;
        s.suppression += agent.suppression;
    }
    out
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
        let (centroid, status, target, morale) = if own {
            let centroid = summary.map_or(visible_centroid, |x| x.centroid);
            let status = summary.map_or(SquadStatus::Holding, |x| x.status);
            let target =
                objective(squad, src.home, src.zones, src.map).map_or(centroid, |d| d.point);
            let morale = (squad.morale.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
            (centroid, status, target, morale)
        } else {
            // A running or pinned squad can be seen from across the field; orders can't.
            let status = if squad.state.routed() {
                SquadStatus::Routed
            } else if summary.is_some_and(|x| x.pinned) {
                SquadStatus::Pinned
            } else {
                SquadStatus::Unknown
            };
            (visible_centroid, status, visible_centroid, 0)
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
    }
    count
}

/// Each destructible's state word. An enemy garrison counts only its visible occupants,
/// and shows its side only if one is seen.
fn buildings(map: &Map, view: View, held: &[Held], bytes: &mut Vec<u8>) {
    for (d, h) in map.destructibles().iter().zip(held) {
        let destroyed = u32::from(d.state == DestructibleState::Destroyed);
        let (side, count) = match (view, h.side) {
            (_, None) => (None, 0),
            (View::All, Some(side)) => (Some(side), h.all),
            (View::Side { side: me }, Some(side)) if side == me => (Some(side), h.all),
            (View::Side { .. }, Some(side)) => ((h.visible > 0).then_some(side), h.visible),
        };
        let side = side.map_or(NO_SIDE, |s| u32::from(s as u8));
        word(bytes, destroyed | (side << 8) | (count.min(0xffff) << 16));
    }
}

/// Side in bits 0–7, visual state in bits 8–11, seated in bit 12, the squad's slot index in
/// bits 16–31 (so the client can highlight a squad).
fn style(agent: &Agent, squad: &Squad, seated: bool, content: &Content) -> u32 {
    let slot = SquadRef::of(agent.squad).index & 0xffff;
    let visual = visual(agent, squad, content) as u32;
    u32::from(squad.side as u8) | (visual << 8) | (u32::from(seated) << 12) | (slot << 16)
}

/// Routing outranks pinned, and pinned outranks suppressed.
fn visual(agent: &Agent, squad: &Squad, content: &Content) -> Visual {
    let s = &content.combat().suppression;
    if squad.state.routed() {
        Visual::Routing
    } else if agent.suppression >= s.pinned {
        Visual::Pinned
    } else if agent.suppression >= s.suppressed {
        Visual::Suppressed
    } else {
        Visual::Steady
    }
}
