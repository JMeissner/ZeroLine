//! How often each soldier steers and picks his stance this tick. A soldier whose squad is
//! out of contact does both only every `outOfContact.every` ticks, a share of them each tick
//! (by agent slot), and moves every tick on his last velocity: in a large battle most
//! soldiers march, wait at their posts or sit in reserve, far from any enemy. A squad is in
//! contact while it falls back or runs, or while an enemy squad is within the longer of the
//! two's reaches (sight or weapon range) plus `outOfContact.margin`; and for the tick its
//! order or state changes, so its soldiers react to that at once. Derived each tick from
//! last tick's rosters, never stored; the schedule is fixed by the clock and the slots, so
//! it's deterministic.

use slotmap::SecondaryMap;

use crate::behavior::SquadState;
use crate::content::Content;
use crate::core::clock::Tick;
use crate::core::ids::{AgentId, SquadId, key_parts};
use crate::core::math::{Scalar, Vec2};
use crate::forces::{Rosters, Side, SquadOrder, Squads};

/// Each squad's order and state at the start of the tick.
pub struct Intents(SecondaryMap<SquadId, (SquadOrder, SquadState)>);

impl Intents {
    pub fn of(squads: &Squads) -> Intents {
        Intents(
            squads
                .iter()
                .map(|(id, s)| (id, (s.order, s.state)))
                .collect(),
        )
    }
}

pub struct Cadence {
    every: u32,
    clock: Tick,
    /// The squads out of contact.
    calm: SecondaryMap<SquadId, ()>,
}

/// A squad as contact sees it: where, how wide, how far it reaches.
struct Presence {
    side: Side,
    at: Vec2,
    extent: Scalar,
    reach: Scalar,
}

impl Cadence {
    /// `before`: the squads' orders and states at the start of the tick.
    pub fn new(
        squads: &Squads,
        before: &Intents,
        rosters: &Rosters,
        content: &Content,
        clock: Tick,
    ) -> Cadence {
        let rules = content.behavior();
        let every = rules.out_of_contact_every.max(1);
        let mut calm = SecondaryMap::new();
        if every == 1 {
            return Cadence { every, clock, calm };
        }
        let present: Vec<(SquadId, Presence)> = squads
            .iter()
            .filter_map(|(id, squad)| {
                let roster = rosters.get(id)?;
                let unit = content.unit(squad.unit);
                let reach = unit.sight.max(content.weapon(unit.weapon).range);
                let presence = Presence {
                    side: squad.side,
                    at: roster.centroid,
                    extent: roster.extent,
                    reach,
                };
                Some((id, presence))
            })
            .collect();
        let margin = rules.out_of_contact_margin;
        // Contact is the same both ways: each defender against each attacker, once.
        let mut near = vec![false; present.len()];
        for (i, (_, me)) in present.iter().enumerate() {
            if me.side != Side::Defender {
                continue;
            }
            for (j, (_, them)) in present.iter().enumerate() {
                if them.side == me.side {
                    continue;
                }
                let r = me.reach.max(them.reach) + margin + me.extent + them.extent;
                if (them.at - me.at).length_squared() <= r * r {
                    near[i] = true;
                    near[j] = true;
                }
            }
        }
        for ((id, _), near) in present.iter().zip(near) {
            let steady = squads.get(*id).is_some_and(|s| {
                !s.state.shaken() && before.0.get(*id) == Some(&(s.order, s.state))
            });
            if steady && !near {
                calm.insert(*id, ());
            }
        }
        Cadence { every, clock, calm }
    }

    /// Every soldier, every tick (for tests of a single system).
    #[cfg(test)]
    pub fn every_tick() -> Cadence {
        Cadence {
            every: 1,
            clock: Tick(0),
            calm: SecondaryMap::new(),
        }
    }

    /// Whether `agent`, of `squad`, steers and picks his stance this tick.
    pub fn due(&self, agent: AgentId, squad: SquadId) -> bool {
        !self.calm.contains_key(squad)
            || (key_parts(agent).0 + self.clock.0).is_multiple_of(self.every)
    }

    /// How many ticks a soldier of `squad` goes between steers: he may turn that many ticks'
    /// worth at once.
    pub fn ticks(&self, squad: SquadId) -> u32 {
        if self.calm.contains_key(squad) {
            self.every
        } else {
            1
        }
    }

    /// Whether `squad` is out of contact.
    pub fn calm(&self, squad: SquadId) -> bool {
        self.calm.contains_key(squad)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::clock::Tick;
    use crate::forces::SquadOrder;
    use crate::testing::{TestMap, TestWorld, at};
    use crate::world::World;

    /// A defender at the west end of a long strip, an attacker `gap` m east of it.
    fn apart(gap: f32) -> World {
        TestWorld::new()
            .map(TestMap::open(400, 10))
            .squad(
                "soldier",
                Side::Defender,
                SquadOrder::Hold,
                &[at(10.0, 10.0)],
            )
            .squad(
                "soldier",
                Side::Attacker,
                SquadOrder::Hold,
                &[at(10.0 + gap, 10.0)],
            )
            .build()
    }

    fn cadence(w: &World, before: &Intents, clock: u32) -> Cadence {
        Cadence::new(
            &w.forces.squads,
            before,
            &w.rosters,
            &w.content,
            Tick(clock),
        )
    }

    fn calm(w: &World, before: &Intents) -> Vec<bool> {
        let c = cadence(w, before, 0);
        w.forces.squads.iter().map(|(id, _)| c.calm(id)).collect()
    }

    #[test]
    fn far_from_any_enemy_each_soldier_steers_once_every_few_ticks() {
        let w = apart(700.0);
        let before = Intents::of(&w.forces.squads);
        assert_eq!(calm(&w, &before), [true, true]);
        let every = w.content.behavior().out_of_contact_every;
        for (id, a) in w.forces.agents.iter() {
            let due: Vec<u32> = (0..2 * every)
                .filter(|&t| cadence(&w, &before, t).due(id, a.squad))
                .collect();
            assert_eq!(due.len(), 2, "{due:?}");
            assert_eq!(due[1] - due[0], every);
            assert_eq!(cadence(&w, &before, 0).ticks(a.squad), every);
        }
    }

    #[test]
    fn within_reach_and_margin_of_an_enemy_every_tick() {
        // Sight 140 m (rifles reach less): in contact within 140 + 50 m, plus extents.
        let near = apart(180.0);
        assert_eq!(
            calm(&near, &Intents::of(&near.forces.squads)),
            [false, false]
        );
        let far = apart(200.0);
        assert_eq!(calm(&far, &Intents::of(&far.forces.squads)), [true, true]);
    }

    #[test]
    fn a_squad_whose_order_changed_this_tick_steers_at_once() {
        let mut w = apart(700.0);
        let before = Intents::of(&w.forces.squads);
        let id = w.forces.squads.iter().next().unwrap().0;
        w.forces.squads.get_mut(id).unwrap().order = SquadOrder::MoveTo { to: at(50.0, 10.0) };
        let c = cadence(&w, &before, 0);
        assert!(!c.calm(id));
        assert_eq!(c.ticks(id), 1);
    }
}
