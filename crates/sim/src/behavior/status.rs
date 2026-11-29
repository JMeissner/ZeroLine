//! A squad's status (holding, moving, arrived, no route): derived from its order, its
//! agents' positions and the flow field, never stored.

use slotmap::SecondaryMap;

use crate::behavior::Arrivals;
use crate::content::Content;
use crate::core::ids::SquadId;
use crate::core::math::{Scalar, Vec2};
use crate::forces::{Agents, SquadOrder, Squads};
use crate::map::Map;
use crate::movement::flow_fields::{FlowFields, key_of};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum SquadStatus {
    Holding = 0,
    Moving = 1,
    /// Every soldier is within one rank (`spacing`) of its slot's radius (`Arrivals`).
    Arrived = 2,
    /// Moving, but no soldier stands where the target can be reached from.
    NoRoute = 3,
    /// An enemy squad in a fog-filtered snapshot: its orders aren't known.
    Unknown = 0xff,
}

impl SquadStatus {
    pub const ALL: [SquadStatus; 5] = [
        SquadStatus::Holding,
        SquadStatus::Moving,
        SquadStatus::Arrived,
        SquadStatus::NoRoute,
        SquadStatus::Unknown,
    ];

    pub fn from_code(code: u8) -> Option<SquadStatus> {
        SquadStatus::ALL.into_iter().find(|s| *s as u8 == code)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SquadSummary {
    /// The mean position of its agents (the squad's own position isn't stored).
    pub centroid: Vec2,
    pub agents: u32,
    pub status: SquadStatus,
}

#[derive(Default)]
struct Tally {
    sum: Vec2,
    agents: u32,
    /// Agents standing where the field has a route from.
    routed: u32,
    /// Agents farther from the target than the arrived distance.
    away: u32,
}

/// Every squad's centroid and status, in one pass over the agents.
#[allow(clippy::cast_precision_loss)] // agent counts are far below 2^24
pub fn summarize(
    agents: &Agents,
    squads: &Squads,
    fields: &FlowFields,
    map: &Map,
    content: &Content,
) -> SecondaryMap<SquadId, SquadSummary> {
    let arrivals = Arrivals::new(squads, content, map);
    let mut tallies: SecondaryMap<SquadId, Tally> = SecondaryMap::new();
    for (id, _) in squads.iter() {
        tallies.insert(id, Tally::default());
    }
    for (_, agent) in agents.iter() {
        let Some(squad) = squads.get(agent.squad) else {
            continue;
        };
        let tally = &mut tallies[agent.squad];
        tally.sum += agent.pos;
        tally.agents += 1;
        if let (SquadOrder::MoveTo { .. }, Some(slot)) = (squad.order, arrivals.slot(agent.squad)) {
            let done = slot.radius + content.spacing_of(squad.unit);
            if (agent.pos - slot.point).length_squared() > done * done {
                tally.away += 1;
            }
            let field = key_of(squad, content, map).and_then(|k| fields.get(&k));
            let class = content.class_of(squad.unit);
            let routed = map.cell_at(agent.pos).is_some_and(|cell| {
                class.passable(map.ground().get(cell).kind())
                    && field.is_none_or(|f| f.has_route(cell))
            });
            if routed {
                tally.routed += 1;
            }
        }
    }

    let mut out = SecondaryMap::new();
    for (id, squad) in squads.iter() {
        let t = &tallies[id];
        let status = match squad.order {
            SquadOrder::Hold => SquadStatus::Holding,
            SquadOrder::MoveTo { .. } if t.agents > 0 && t.routed == 0 => SquadStatus::NoRoute,
            SquadOrder::MoveTo { .. } if t.agents > 0 && t.away == 0 => SquadStatus::Arrived,
            SquadOrder::MoveTo { .. } => SquadStatus::Moving,
        };
        let centroid = if t.agents > 0 {
            t.sum / t.agents as Scalar
        } else {
            Vec2::ZERO
        };
        out.insert(
            id,
            SquadSummary {
                centroid,
                agents: t.agents,
                status,
            },
        );
    }
    out
}
