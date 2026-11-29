//! Packing a snapshot for one `View`: agents and squads in store order (only what the
//! viewer may see), destructibles in map order, then the viewer's fog. Visual states are
//! derived here, never stored.

use slotmap::SecondaryMap;

use crate::behavior::{SquadStatus, SquadSummary, Stance, Stances, objective};
use crate::content::Content;
use crate::core::clock::Tick;
use crate::core::ids::SquadId;
use crate::core::math::{Scalar, Vec2};
use crate::forces::{Agent, Forces, PerSide, Side, Squad, SquadRef};
use crate::map::{DestructibleState, Map};
use crate::output::snapshot::{LAYOUT, NO_SIDE, Snapshot, View, Visual};
use crate::vision::Vision;

/// What a snapshot is packed from.
pub struct Sources<'a> {
    pub clock: Tick,
    pub forces: &'a Forces,
    pub summaries: &'a SecondaryMap<SquadId, SquadSummary>,
    pub stances: &'a Stances,
    pub map: &'a Map,
    pub vision: &'a Vision,
    pub content: &'a Content,
    pub rally: &'a PerSide<Vec2>,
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
    // The header, with the agent and squad counts patched in once known.
    for v in [
        LAYOUT.version,
        src.clock.0,
        0,
        0,
        destructibles as u32,
        view.code(),
        fog.len() as u32,
    ] {
        word(&mut bytes, v);
    }
    let agents = agents(src, view, &mut bytes);
    let squads = squads(src, view, &agents.seen, &mut bytes);
    buildings(src.map, view, &agents.held, &mut bytes);
    for &w in fog {
        word(&mut bytes, w);
    }

    let patch = |bytes: &mut Vec<u8>, at: u32, v: u32| {
        bytes[at as usize..at as usize + 4].copy_from_slice(&v.to_le_bytes());
    };
    patch(&mut bytes, LAYOUT.header.agent_count, agents.count);
    patch(&mut bytes, LAYOUT.header.squad_count, squads);
    Snapshot { bytes }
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
            let target = objective(squad, src.rally, src.map).map_or(centroid, |d| d.point);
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
