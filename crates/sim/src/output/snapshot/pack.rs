//! Packing a snapshot for one `View`: agents and squads in store order (only what the
//! viewer may see), destructibles in map order, then the viewer's fog.

use slotmap::SecondaryMap;

use crate::behavior::{SquadStatus, SquadSummary};
use crate::core::clock::Tick;
use crate::core::ids::SquadId;
use crate::core::math::{Scalar, Vec2};
use crate::forces::{Agent, Forces, SquadOrder, SquadRef};
use crate::map::{DestructibleState, Map};
use crate::output::snapshot::{LAYOUT, Snapshot, View};
use crate::vision::Vision;

/// What the viewer sees of one squad.
#[derive(Clone, Copy, Default)]
struct Seen {
    count: u32,
    sum: Vec2,
    suppression: Scalar,
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)] // counts are far below u32::MAX; suppression is 0–1
pub fn pack(
    clock: Tick,
    forces: &Forces,
    summaries: &SecondaryMap<SquadId, SquadSummary>,
    map: &Map,
    vision: &Vision,
    view: View,
) -> Snapshot {
    let destructibles = map.destructibles().len();
    let fog: &[u32] = match view {
        View::Side { side } => vision.fog(side).current.words(),
        View::All => &[],
    };
    let mut bytes = Vec::with_capacity(
        LAYOUT.header.bytes as usize
            + forces.agents.len() * LAYOUT.agent.stride as usize
            + forces.squads.len() * LAYOUT.squad.stride as usize
            + destructibles * LAYOUT.destructible.stride as usize
            + fog.len() * LAYOUT.fog.stride as usize,
    );
    let word = |bytes: &mut Vec<u8>, v: u32| bytes.extend_from_slice(&v.to_le_bytes());
    let float = |bytes: &mut Vec<u8>, v: f32| bytes.extend_from_slice(&v.to_le_bytes());

    // The header, with the agent and squad counts patched in once known.
    for v in [
        LAYOUT.version,
        clock.0,
        0,
        0,
        destructibles as u32,
        view.code(),
        fog.len() as u32,
    ] {
        word(&mut bytes, v);
    }

    let mut seen: SecondaryMap<SquadId, Seen> = SecondaryMap::new();
    let mut agents = 0u32;
    for (_, agent) in forces.agents.iter() {
        let Some(squad) = forces.squads.get(agent.squad) else {
            continue;
        };
        let visible = match view {
            View::All => true,
            View::Side { side } => squad.side == side || vision.sees(side, agent.pos),
        };
        if !visible {
            continue;
        }
        agents += 1;
        for v in [agent.prev_pos.x, agent.prev_pos.y, agent.pos.x, agent.pos.y] {
            float(&mut bytes, v);
        }
        word(&mut bytes, style(agent, squad.side as u8));
        let s = match seen.entry(agent.squad) {
            Some(e) => e.or_insert_with(Seen::default),
            None => continue,
        };
        s.count += 1;
        s.sum += agent.pos;
        s.suppression += agent.suppression;
    }

    let mut squads = 0u32;
    for (id, squad) in forces.squads.iter() {
        let Some(s) = seen.get(id).copied() else {
            continue; // nothing of it is visible
        };
        let own = match view {
            View::All => true,
            View::Side { side } => squad.side == side,
        };
        let visible_centroid = s.sum / s.count as Scalar;
        let (centroid, status, target) = if own {
            let summary = summaries.get(id).copied();
            let centroid = summary.map_or(visible_centroid, |x| x.centroid);
            let status = summary.map_or(SquadStatus::Holding, |x| x.status);
            let target = match squad.order {
                SquadOrder::Hold => centroid,
                SquadOrder::MoveTo { to } => to,
            };
            (centroid, status, target)
        } else {
            (visible_centroid, SquadStatus::Unknown, visible_centroid)
        };
        squads += 1;
        let info = u32::from(squad.unit.0)
            | (u32::from(squad.side as u8) << 16)
            | (u32::from(status as u8) << 24);
        squad_record(&mut bytes, SquadRef::of(id), info, s, [centroid, target]);
    }
    for d in map.destructibles() {
        word(
            &mut bytes,
            u32::from(d.state == DestructibleState::Destroyed),
        );
    }
    for &w in fog {
        word(&mut bytes, w);
    }

    let patch = |bytes: &mut Vec<u8>, at: u32, v: u32| {
        bytes[at as usize..at as usize + 4].copy_from_slice(&v.to_le_bytes());
    };
    patch(&mut bytes, LAYOUT.header.agent_count, agents);
    patch(&mut bytes, LAYOUT.header.squad_count, squads);
    Snapshot { bytes }
}

/// One squad record: ref, info, strength (from what's seen of it), centroid and target.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)] // counts are far below u32::MAX; suppression is 0–1
fn squad_record(bytes: &mut Vec<u8>, r: SquadRef, info: u32, s: Seen, points: [Vec2; 2]) {
    let suppression = (s.suppression / s.count as Scalar * 255.0 + 0.5) as u32;
    let strength = s.count.min(0xffff) | (suppression.min(255) << 16);
    for w in [r.index, r.version, info, strength] {
        bytes.extend_from_slice(&w.to_le_bytes());
    }
    for p in points {
        bytes.extend_from_slice(&p.x.to_le_bytes());
        bytes.extend_from_slice(&p.y.to_le_bytes());
    }
}

/// Side in bits 0–7, visual state in bits 8–15 (always 0 until M5 derives huddled,
/// routing, …), the squad's slot index in bits 16–31 (so the client can highlight a squad).
fn style(agent: &Agent, side: u8) -> u32 {
    let slot = SquadRef::of(agent.squad).index & 0xffff;
    u32::from(side) | (slot << 16)
}
