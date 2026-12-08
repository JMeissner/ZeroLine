//! A squad's status, as the client shows it: derived from its state, its order, its
//! soldiers (pinned, seated) and the flow field, never stored.
//!
//! Precedence: routed, falling back, pinned, garrisoned, building, then the state's own
//! status.

use slotmap::SecondaryMap;

use crate::behavior::SquadState;
use crate::behavior::stances::{Stance, Stances};
use crate::content::Content;
use crate::core::ids::SquadId;
use crate::core::math::{Scalar, Vec2};
use crate::forces::{Agents, PerSide, SquadOrder, Squads};
use crate::map::Map;
use crate::movement::flow_fields::{FlowFields, key_of};
use crate::zones::Zones;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum SquadStatus {
    Holding = 0,
    Moving = 1,
    /// Holding at its order's target.
    Arrived = 2,
    /// Moving, but no soldier stands where the target can be reached from.
    NoRoute = 3,
    InContact = 4,
    Assaulting = 5,
    FallingBack = 6,
    Routed = 7,
    /// Some of its soldiers sit in a building.
    Garrisoned = 8,
    /// At least half its soldiers are pinned.
    Pinned = 9,
    /// Engineers at work on a site: some of them dig at its next cell.
    Building = 10,
    /// An enemy squad in a fog-filtered snapshot that isn't visibly routed or pinned: its
    /// orders aren't known.
    Unknown = 0xff,
}

impl SquadStatus {
    pub const ALL: [SquadStatus; 12] = [
        SquadStatus::Holding,
        SquadStatus::Moving,
        SquadStatus::Arrived,
        SquadStatus::NoRoute,
        SquadStatus::InContact,
        SquadStatus::Assaulting,
        SquadStatus::FallingBack,
        SquadStatus::Routed,
        SquadStatus::Garrisoned,
        SquadStatus::Pinned,
        SquadStatus::Building,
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
    /// At least half its soldiers are pinned (visible to the enemy too).
    pub pinned: bool,
}

#[derive(Default)]
struct Tally {
    sum: Vec2,
    agents: u32,
    /// Agents standing where the field has a route from.
    on_route: u32,
    pinned: u32,
    seated: u32,
    /// Agents at work on their squad's site (`construction::at_work`).
    building: u32,
}

/// What `summarize` reads.
pub struct Picture<'a> {
    pub agents: &'a Agents,
    pub squads: &'a Squads,
    pub stances: &'a Stances,
    pub fields: &'a FlowFields,
    pub map: &'a Map,
    pub content: &'a Content,
    pub home: &'a PerSide<Vec2>,
    pub zones: &'a Zones,
}

/// Every squad's centroid and status, in one pass over the agents.
#[allow(clippy::cast_precision_loss)] // agent counts are far below 2^24
pub fn summarize(p: &Picture<'_>) -> SecondaryMap<SquadId, SquadSummary> {
    let rules = p.content.combat();
    let mut tallies: SecondaryMap<SquadId, Tally> = SecondaryMap::new();
    // Where each squad of engineers builds now: the same rule as `construction::work`.
    let mut sites: SecondaryMap<SquadId, crate::construction::WorkPlace> = SecondaryMap::new();
    for (id, squad) in p.squads.iter() {
        tallies.insert(id, Tally::default());
        if let Some((_, place)) = crate::construction::work_site(squad, p.map, p.content) {
            sites.insert(id, place);
        }
    }
    for (id, agent) in p.agents.iter() {
        let Some(squad) = p.squads.get(agent.squad) else {
            continue;
        };
        let tally = &mut tallies[agent.squad];
        tally.sum += agent.pos;
        tally.agents += 1;
        if rules.pinned(agent.suppression) {
            tally.pinned += 1;
        }
        if matches!(p.stances.get(id), Stance::Seated { .. }) {
            tally.seated += 1;
        }
        if sites
            .get(agent.squad)
            .is_some_and(|&place| crate::construction::at_work(agent, place, rules))
        {
            tally.building += 1;
        }
        if matches!(squad.state, SquadState::Advancing | SquadState::Assaulting) {
            let field =
                key_of(squad, p.home, p.zones, p.content, p.map).and_then(|k| p.fields.get(&k));
            let class = p.content.class_of(squad.unit);
            let routed = p.map.cell_at(agent.pos).is_some_and(|cell| {
                class.passable(p.map.ground().get(cell).kind())
                    && field.is_none_or(|f| f.has_route(cell))
            });
            if routed {
                tally.on_route += 1;
            }
        }
    }

    let mut out = SecondaryMap::new();
    for (id, squad) in p.squads.iter() {
        let t = &tallies[id];
        let pinned = t.agents > 0 && 2 * t.pinned >= t.agents;
        let lost = t.agents > 0 && t.on_route == 0;
        let status = match squad.state {
            SquadState::Routed { .. } => SquadStatus::Routed,
            SquadState::FallingBack { .. } => SquadStatus::FallingBack,
            _ if pinned => SquadStatus::Pinned,
            _ if t.seated > 0 => SquadStatus::Garrisoned,
            _ if t.building > 0 => SquadStatus::Building,
            SquadState::Holding => match squad.order {
                SquadOrder::MoveTo { .. }
                | SquadOrder::Assault { .. }
                | SquadOrder::Wire { .. } => SquadStatus::Arrived,
                SquadOrder::Hold
                | SquadOrder::Garrison { .. }
                | SquadOrder::HoldZone { .. }
                | SquadOrder::Construct { .. }
                | SquadOrder::Emplaced { .. } => SquadStatus::Holding,
            },
            SquadState::InContact { .. } => SquadStatus::InContact,
            SquadState::Advancing | SquadState::Assaulting if lost => SquadStatus::NoRoute,
            SquadState::Advancing => SquadStatus::Moving,
            SquadState::Assaulting => SquadStatus::Assaulting,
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
                pinned,
            },
        );
    }
    out
}
