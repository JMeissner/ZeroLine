//! Damage: the only writer of agents' health and suppression, and the only place agents
//! and squads are removed (the dead, and the squads sold back in prep). "Why did this agent
//! die?" has one place to look: `apply_hits`, and its `Hit` says who caused it.

use crate::content::Content;
use crate::core::events::{Death, EventQueue, Hit, Withdraw};
use crate::core::ids::SquadId;
use crate::forces::{Agents, Forces, SquadRef};
use crate::output::PresentationEvent;

/// Lets every agent's suppression recover by one tick, then applies the tick's hits in
/// order. An agent whose health reaches zero gets one `Death`; later hits on it this tick
/// do nothing.
pub fn apply_hits(
    agents: &mut Agents,
    content: &Content,
    hits: &EventQueue<Hit>,
    deaths: &mut EventQueue<Death>,
) {
    let recovery = content.combat().recovery;
    for (_, a) in agents.iter_mut() {
        a.suppression = (a.suppression - recovery).max(0.0);
    }
    for hit in hits {
        let Some(a) = agents.get_mut(hit.target) else {
            continue;
        };
        if a.health <= 0.0 {
            continue;
        }
        a.health -= hit.damage;
        a.suppression = (a.suppression + hit.suppression).min(1.0);
        if a.health <= 0.0 {
            deaths.push(Death {
                agent: hit.target,
                squad: a.squad,
                at: a.pos,
                source: hit.source,
            });
        }
    }
}

/// Removes the squads withdrawn this tick with all their agents (pushing `SquadWithdrawn`),
/// then the agents that died this tick, and the squads left without any. Pushes `Killed`
/// for each agent and `SquadDestroyed` for each squad.
pub fn despawn_dead(
    forces: &mut Forces,
    deaths: &EventQueue<Death>,
    withdrawn: &EventQueue<Withdraw>,
    out: &mut EventQueue<PresentationEvent>,
) {
    if !withdrawn.is_empty() {
        let gone: Vec<SquadId> = withdrawn.iter().map(|w| w.squad).collect();
        let agents: Vec<_> = forces
            .agents
            .iter()
            .filter(|(_, a)| gone.contains(&a.squad))
            .map(|(id, _)| id)
            .collect();
        for id in agents {
            forces.agents.remove(id);
        }
        for squad in gone {
            if forces.squads.remove(squad).is_some() {
                out.push(PresentationEvent::SquadWithdrawn {
                    squad: SquadRef::of(squad),
                });
            }
        }
    }
    if deaths.is_empty() {
        return;
    }
    // Per squad hit: where its last soldier to die this tick fell.
    let mut hit_squads: Vec<(SquadId, crate::core::math::Vec2)> = Vec::new();
    for d in deaths {
        let Some(agent) = forces.agents.remove(d.agent) else {
            continue;
        };
        if let Some(squad) = forces.squads.get(d.squad) {
            out.push(PresentationEvent::Killed {
                at: d.at,
                heading: agent.heading,
                unit: squad.unit.0,
                side: squad.side,
                by: d.source,
            });
        }
        match hit_squads.iter_mut().find(|(s, _)| *s == d.squad) {
            Some(hit) => hit.1 = d.at,
            None => hit_squads.push((d.squad, d.at)),
        }
    }
    let mut alive = vec![false; hit_squads.len()];
    for (_, a) in forces.agents.iter() {
        if let Some(i) = hit_squads.iter().position(|(s, _)| *s == a.squad) {
            alive[i] = true;
        }
    }
    for ((squad, at), alive) in hit_squads.into_iter().zip(alive) {
        if alive {
            continue;
        }
        if let Some(gone) = forces.squads.remove(squad) {
            out.push(PresentationEvent::SquadDestroyed {
                squad: SquadRef::of(squad),
                side: gone.side,
                unit: gone.unit.0,
                at,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::events::{Blast, Cause};
    use crate::core::ids::AgentId;
    use crate::forces::{Side, SquadOrder};
    use crate::testing::{TestWorld, at};
    use crate::world::World;
    use proptest::prelude::*;

    fn world() -> World {
        TestWorld::new()
            .squad(
                "soldier",
                Side::Attacker,
                SquadOrder::Hold,
                &[at(1.0, 1.0), at(3.0, 1.0)],
            )
            .squad("soldier", Side::Defender, SquadOrder::Hold, &[at(9.0, 9.0)])
            .build()
    }

    fn ids(w: &World) -> Vec<AgentId> {
        w.forces.agents.iter().map(|(id, _)| id).collect()
    }

    fn hit(target: AgentId, damage: f32, suppression: f32) -> Hit {
        Hit {
            target,
            source: Cause::Blast {
                from: Blast::Mine { structure: 0 },
            },
            damage,
            suppression,
        }
    }

    fn apply(w: &mut World, hits: &[Hit]) -> Vec<Death> {
        let mut q = EventQueue::default();
        for h in hits {
            q.push(*h);
        }
        let mut deaths = EventQueue::default();
        apply_hits(&mut w.forces.agents, &w.content, &q, &mut deaths);
        deaths.drain().collect()
    }

    #[test]
    fn recovery_comes_before_the_hits_and_suppression_clamps() {
        let mut w = world();
        let a = ids(&w)[0];
        w.forces.agents.get_mut(a).unwrap().suppression = 0.5;
        apply(&mut w, &[hit(a, 0.0, 0.3), hit(a, 0.0, 0.9)]);
        assert!((w.forces.agents.get(a).unwrap().suppression - 1.0).abs() < 1e-6);
        apply(&mut w, &[]);
        let recovery = w.content.combat().recovery;
        let s = w.forces.agents.get(a).unwrap().suppression;
        assert!((s - (1.0 - recovery)).abs() < 1e-6, "{s}");
    }

    #[test]
    fn a_near_miss_only_suppresses() {
        let mut w = world();
        let a = ids(&w)[0];
        let deaths = apply(&mut w, &[hit(a, 0.0, 0.2)]);
        assert_eq!(deaths, []);
        let agent = w.forces.agents.get(a).unwrap();
        assert!((agent.health - 100.0).abs() < 1e-6);
        assert!(agent.suppression > 0.19);
    }

    #[test]
    fn a_killing_blow_is_one_death() {
        let mut w = world();
        let a = ids(&w)[0];
        let deaths = apply(
            &mut w,
            &[hit(a, 60.0, 0.0), hit(a, 60.0, 0.0), hit(a, 60.0, 0.0)],
        );
        assert_eq!(deaths.len(), 1);
        assert_eq!(deaths[0].agent, a);
        assert_eq!(deaths[0].at, at(1.0, 1.0));
    }

    #[test]
    fn the_dead_are_removed_and_so_is_a_squad_without_soldiers() {
        let mut w = world();
        let all = ids(&w);
        let deaths = apply(&mut w, &[hit(all[0], 200.0, 0.0), hit(all[2], 200.0, 0.0)]);
        let mut q = EventQueue::default();
        for d in deaths {
            q.push(d);
        }
        let defenders = w.forces.agents.get(all[2]).unwrap().squad;
        let mut out = EventQueue::default();
        despawn_dead(&mut w.forces, &q, &EventQueue::default(), &mut out);
        assert_eq!(w.forces.agents.len(), 1);
        assert_eq!(w.forces.squads.len(), 1);
        let out: Vec<PresentationEvent> = out.drain().collect();
        assert_eq!(out.len(), 3);
        assert!(matches!(
            out[0],
            PresentationEvent::Killed {
                side: Side::Attacker,
                ..
            }
        ));
        assert_eq!(
            out[2],
            PresentationEvent::SquadDestroyed {
                squad: SquadRef::of(defenders),
                side: Side::Defender,
                unit: 0,
                at: q.iter().last().unwrap().at,
            }
        );
    }

    #[test]
    fn a_withdrawn_squad_leaves_with_all_its_soldiers() {
        let mut w = world();
        let attackers = w.forces.agents.iter().next().unwrap().1.squad;
        let mut q = EventQueue::default();
        q.push(Withdraw { squad: attackers });
        let mut out = EventQueue::default();
        despawn_dead(&mut w.forces, &EventQueue::default(), &q, &mut out);
        assert_eq!(w.forces.agents.len(), 1);
        assert_eq!(w.forces.squads.len(), 1);
        let out: Vec<PresentationEvent> = out.drain().collect();
        assert_eq!(
            out,
            [PresentationEvent::SquadWithdrawn {
                squad: SquadRef::of(attackers)
            }]
        );
    }

    proptest! {
        #[test]
        fn health_and_suppression_stay_in_bounds(
            hits in prop::collection::vec((0usize..3, 0.0f32..80.0, 0.0f32..1.0), 0..40)
        ) {
            let mut w = world();
            let all = ids(&w);
            for (i, damage, suppression) in hits {
                apply(&mut w, &[hit(all[i], damage, suppression)]);
                for (_, a) in w.forces.agents.iter() {
                    prop_assert!(a.health <= 100.0);
                    prop_assert!((0.0..=1.0).contains(&a.suppression));
                }
            }
        }
    }
}
