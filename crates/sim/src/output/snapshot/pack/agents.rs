//! The agent section: the records the viewer may see, each with where it faces; and, from
//! every agent, what the viewer sees of each squad and who sits in each building.
//!
//! The facing word holds the heading in bits 0–15 and the bearing (where its weapon points)
//! in bits 16–31, each a fraction of a full turn. The bearing is derived here: toward the
//! living target the agent is engaging, otherwise its heading.

use slotmap::SecondaryMap;

use crate::behavior::Stance;
use crate::combat::Aim;
use crate::content::Content;
use crate::core::clock::Tick;
use crate::core::ids::{AgentId, SquadId};
use crate::core::math::{Scalar, TAU, Vec2, wrap_angle};
use crate::forces::{Agent, Agents as AgentStore, Side, Squad, SquadRef};
use crate::output::snapshot::pack::{Sources, float, word};
use crate::output::snapshot::{Mount, View, Visual};

/// What the viewer sees of one squad.
#[derive(Clone, Copy, Default)]
pub(super) struct Seen {
    pub(super) count: u32,
    pub(super) sum: Vec2,
    pub(super) suppression: Scalar,
}

/// Who sits in one building, as the viewer sees it.
#[derive(Clone, Copy, Default)]
pub(super) struct Held {
    pub(super) side: Option<Side>,
    pub(super) all: u32,
    pub(super) visible: u32,
}

/// What the agent section found, for the squad and destructible sections.
pub(super) struct Agents {
    pub(super) count: u32,
    pub(super) seen: SecondaryMap<SquadId, Seen>,
    pub(super) held: Vec<Held>,
}

/// The agent records the viewer may see; and, from every agent, what's seen of each squad
/// and who sits in each building.
pub(super) fn agents(src: &Sources<'_>, view: View, bytes: &mut Vec<u8>) -> Agents {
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
        let mount = mount(src.combat.mount(id), src.clock);
        word(bytes, style(agent, squad, seated, mount, src.content));
        word(bytes, facing(id, agent, &forces.agents, src));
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

/// Side in bits 0–7, visual state in bits 8–11, seated in bit 12, the mount in bits 13–14,
/// the squad's slot index in bits 16–31 (so the client can highlight a squad).
fn style(agent: &Agent, squad: &Squad, seated: bool, mount: Mount, content: &Content) -> u32 {
    let slot = SquadRef::of(agent.squad).index & 0xffff;
    let visual = visual(agent, squad, content) as u32;
    u32::from(squad.side as u8)
        | (visual << 8)
        | (u32::from(seated) << 12)
        | ((mount as u32) << 13)
        | (slot << 16)
}

/// A soldier's mount, from the tick it's (or will be) ready.
fn mount(ready_at: Option<Tick>, now: Tick) -> Mount {
    match ready_at {
        None => Mount::None,
        Some(t) if now < t => Mount::SettingUp,
        Some(_) => Mount::SetUp,
    }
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

/// The heading in bits 0–15, the bearing in bits 16–31 (toward his target: a soldier, or an
/// aircraft he fires at).
fn facing(id: AgentId, agent: &Agent, agents: &AgentStore, src: &Sources<'_>) -> u32 {
    let bearing = match src.combat.aim(id) {
        Some(Aim::Engaging { target, .. }) => agents
            .get(target)
            .map_or(agent.heading, |t| (t.pos - agent.pos).angle()),
        Some(Aim::Tracking { aircraft, .. }) => src
            .air
            .get(aircraft)
            .map_or(agent.heading, |a| (a.pos - agent.pos).angle()),
        Some(Aim::Searching { .. }) | None => agent.heading,
    };
    u32::from(angle_word(agent.heading)) | (u32::from(angle_word(bearing)) << 16)
}

/// An angle as a fraction of a full turn, 0–65535 (a turn wraps to 0).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // 0–65536, wrapped
pub(super) fn angle_word(radians: Scalar) -> u16 {
    ((wrap_angle(radians) / TAU * 65536.0 + 0.5) as u32 & 0xffff) as u16
}

#[cfg(test)]
mod tests;
