//! Rosters: each squad's members, centroid, extent, eye and mean suppression. Derived from the agents and
//! rebuilt at the end of every tick (next to the spatial hash), so systems don't scan every
//! agent to find a squad's members.

use slotmap::SecondaryMap;

use crate::core::ids::{AgentId, SquadId};
use crate::core::math::{Scalar, Vec2};
use crate::forces::Agents;

/// One squad's shape this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Roster<'a> {
    /// In agent store order.
    pub members: &'a [AgentId],
    /// The mean position of the members.
    pub centroid: Vec2,
    /// The distance of the farthest member from the centroid, m.
    pub extent: Scalar,
    /// Where the squad looks from: the member nearest the centroid. Unlike the centroid,
    /// it's always where a soldier stands (a centroid can fall inside a building).
    pub eye: Vec2,
    /// The members' mean suppression.
    pub suppression: Scalar,
}

#[derive(Clone, Copy, Debug, Default)]
struct Span {
    start: u32,
    len: u32,
    centroid: Vec2,
    extent: Scalar,
    eye: Vec2,
    suppression: Scalar,
    /// While rebuilding: members placed so far, and the eye's squared distance.
    filled: u32,
    nearest: Scalar,
}

#[derive(Clone, Debug, Default)]
pub struct Rosters {
    spans: SecondaryMap<SquadId, Span>,
    members: Vec<AgentId>,
}

impl Rosters {
    /// Rebuilds every roster from the agents (counting sort by squad: no allocation once
    /// the vectors have grown).
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    pub fn rebuild(&mut self, agents: &Agents) {
        self.spans.clear();
        for (_, a) in agents.iter() {
            match self.spans.get_mut(a.squad) {
                Some(span) => {
                    span.len += 1;
                    span.centroid += a.pos;
                    span.suppression += a.suppression;
                }
                None => {
                    self.spans.insert(
                        a.squad,
                        Span {
                            len: 1,
                            centroid: a.pos,
                            suppression: a.suppression,
                            ..Span::default()
                        },
                    );
                }
            }
        }
        let mut start = 0;
        for (_, span) in &mut self.spans {
            span.start = start;
            start += span.len;
            span.centroid = span.centroid / span.len as Scalar;
            span.suppression /= span.len as Scalar;
            span.nearest = Scalar::INFINITY;
        }
        self.members.clear();
        self.members.resize(start as usize, AgentId::default());
        for (id, a) in agents.iter() {
            let span = &mut self.spans[a.squad];
            self.members[(span.start + span.filled) as usize] = id;
            span.filled += 1;
            let d = (a.pos - span.centroid).length_squared();
            span.extent = span.extent.max(d);
            if d < span.nearest {
                span.nearest = d;
                span.eye = a.pos;
            }
        }
        for (_, span) in &mut self.spans {
            span.extent = span.extent.sqrt();
        }
    }

    /// The roster of a squad with at least one living agent.
    pub fn get(&self, squad: SquadId) -> Option<Roster<'_>> {
        self.spans.get(squad).map(|s| Roster {
            members: &self.members[s.start as usize..(s.start + s.len) as usize],
            centroid: s.centroid,
            extent: s.extent,
            eye: s.eye,
            suppression: s.suppression,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::math::vec2;
    use crate::forces::{Side, SquadOrder};
    use crate::testing::{TestWorld, at};

    #[test]
    fn matches_a_brute_force_pass() {
        let w = TestWorld::new()
            .squad(
                "soldier",
                Side::Attacker,
                SquadOrder::Hold,
                &[at(0.0, 0.0), at(4.0, 0.0), at(2.0, 3.0)],
            )
            .squad("jeep", Side::Defender, SquadOrder::Hold, &[at(20.0, 20.0)])
            .build();
        let mut rosters = Rosters::default();
        rosters.rebuild(&w.forces.agents);
        for (id, _) in w.forces.squads.iter() {
            let r = rosters.get(id).unwrap();
            let members: Vec<AgentId> = w.forces.agents.of_squad(id).map(|(a, _)| a).collect();
            assert_eq!(r.members, members.as_slice());
            let pos: Vec<Vec2> = members
                .iter()
                .map(|&a| w.forces.agents.get(a).unwrap().pos)
                .collect();
            #[allow(clippy::cast_precision_loss)]
            let centroid = pos.iter().fold(Vec2::ZERO, |s, &p| s + p) / pos.len() as Scalar;
            assert!((r.centroid - centroid).length() < 1e-5);
            let extent = pos
                .iter()
                .map(|&p| (p - centroid).length())
                .fold(0.0, Scalar::max);
            assert!((r.extent - extent).abs() < 1e-5);
            let eye = pos
                .iter()
                .min_by(|a, b| {
                    (**a - centroid)
                        .length()
                        .total_cmp(&(**b - centroid).length())
                })
                .unwrap();
            assert_eq!(r.eye, *eye);
        }
        let first = w.forces.squads.iter().next().unwrap().0;
        assert_eq!(rosters.get(first).unwrap().eye, vec2(2.0, 3.0));
    }

    #[test]
    fn a_squad_without_agents_has_no_roster() {
        let mut w = TestWorld::new()
            .squad("soldier", Side::Attacker, SquadOrder::Hold, &[at(1.0, 1.0)])
            .build();
        let (agent, a) = w.forces.agents.iter().next().unwrap();
        let squad = a.squad;
        w.forces.agents.remove(agent);
        let mut rosters = Rosters::default();
        rosters.rebuild(&w.forces.agents);
        assert!(rosters.get(squad).is_none());
    }
}
