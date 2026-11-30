//! Combat: who fires at whom, and what each shot does. The only writer of the aim state
//! and the squads' candidate targets (`Combat`).
//!
//! Squads choose, soldiers aim. Every `scanInterval`, each squad ranks up to three enemy
//! squads it can hurt, sees and reach (`targets::rank`). A soldier without a target picks
//! a random member of one of them that's in his range, seen by his side, and in a clear
//! line of fire, and fires at it until it dies or one of those stops being true. Each shot
//! pushes a `Hit` (`damage` 0 on a miss: near misses suppress) and a `Shot` event.
//! `explode` turns blasts into hits.

mod fire;
mod hit_chance;
mod mines;
mod targets;

pub use hit_chance::{MAX_CHANCE, hit_chance};
pub use mines::mines;
pub use targets::MAX_CANDIDATES;

use slotmap::SecondaryMap;

use crate::content::Content;
use crate::core::clock::Tick;
use crate::core::events::{EventQueue, Explosion, Hit, HitSource};
use crate::core::ids::{AgentId, SquadId};
use crate::core::rng::Rng;
use crate::core::spatial::SpatialHash;
use crate::forces::{Forces, Rosters, SquadRef};
use crate::map::Map;
use crate::output::PresentationEvent;
use crate::vision::Vision;

/// What one soldier's weapon is doing. A soldier without an entry is searching, now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aim {
    /// No target; looks for one at `next_scan`.
    Searching { next_scan: Tick },
    /// Fires at `target` at `next_shot`, if it's still a valid target then.
    Engaging { target: AgentId, next_shot: Tick },
}

#[derive(Clone, Debug, Default)]
pub struct Combat {
    aims: SecondaryMap<AgentId, Aim>,
    /// Per squad, its candidate enemy squads, best first.
    candidates: SecondaryMap<SquadId, Vec<SquadId>>,
}

impl Combat {
    pub fn aim(&self, agent: AgentId) -> Option<Aim> {
        self.aims.get(agent).copied()
    }

    pub fn candidates(&self, squad: SquadId) -> &[SquadId] {
        self.candidates.get(squad).map_or(&[], Vec::as_slice)
    }

    /// Every aim, in agent slot order (for the state hash).
    pub fn aims(&self) -> impl Iterator<Item = (AgentId, &Aim)> {
        self.aims.iter()
    }

    /// Every squad's candidates, in squad slot order (for the state hash).
    pub fn all_candidates(&self) -> impl Iterator<Item = (SquadId, &[SquadId])> {
        self.candidates.iter().map(|(id, c)| (id, c.as_slice()))
    }
}

/// One tick of fire: forget the dead, let the squads due for it rank their candidates,
/// then let every soldier aim or fire, in store order (so rng draws are in a fixed order).
#[allow(clippy::too_many_arguments)] // the stores firing reads, spelled out (architecture §3)
pub fn fire(
    combat: &mut Combat,
    forces: &Forces,
    rosters: &Rosters,
    map: &Map,
    vision: &Vision,
    content: &Content,
    clock: Tick,
    rng: &mut Rng,
    hits: &mut EventQueue<Hit>,
    out: &mut EventQueue<PresentationEvent>,
) {
    combat.aims.retain(|id, _| forces.agents.get(id).is_some());
    combat
        .candidates
        .retain(|id, _| forces.squads.get(id).is_some());

    let field = fire::Field {
        forces,
        rosters,
        map,
        vision,
        content,
        clock,
    };
    let scan = content.combat().scan.0;
    for (id, squad) in forces.squads.iter() {
        let due = clock.0 % scan == SquadRef::of(id).index % scan;
        if !due && combat.candidates.contains_key(id) {
            continue;
        }
        let mut list = combat.candidates.remove(id).unwrap_or_default();
        targets::rank(id, squad, &field, &mut list);
        combat.candidates.insert(id, list);
    }

    let mut out = fire::Out {
        rng,
        hits,
        events: out,
    };
    for (id, agent) in forces.agents.iter() {
        let aim = combat
            .aims
            .get(id)
            .copied()
            .unwrap_or(Aim::Searching { next_scan: clock });
        let next = fire::soldier(combat, &field, &mut out, id, agent, aim);
        combat.aims.insert(id, next);
    }
}

/// Each blast hits every agent within its radius once (positions from the start of the
/// tick, as in the spatial hash), and is shown as an `Explosion`.
pub fn explode(
    spatial: &SpatialHash,
    explosions: &EventQueue<Explosion>,
    hits: &mut EventQueue<Hit>,
    out: &mut EventQueue<PresentationEvent>,
) {
    for e in explosions {
        spatial.for_each_within(e.at, e.radius, |entry| {
            hits.push(Hit {
                target: entry.id,
                source: HitSource::Explosion,
                damage: e.damage,
                suppression: e.suppression,
            });
        });
        out.push(PresentationEvent::Explosion {
            at: e.at,
            radius: e.radius,
        });
    }
}

#[cfg(test)]
mod tests;
