//! Combat: who fires at whom, and what each shot does. The only writer of the aim state
//! and the squads' candidate targets (`Combat`).
//!
//! Squads choose, soldiers aim. Every `scanInterval`, each squad ranks up to three enemy
//! squads it can hurt, sees and reach (`targets::rank`). A soldier without a target picks
//! a random member of one of them that's in his range, seen by his side, and in a clear
//! line of fire, and fires at it until it dies or one of those stops being true. Each shot
//! pushes a `Hit` (`damage` 0 on a miss: near misses suppress) and a `Shot` event; a shell
//! that bursts (a weapon's `blast`) also an `Explosion` where it lands.
//! A lobbed shell (a mortar's, `Trajectory::Arc`) flies over cover at what its side sees and
//! hits nobody when fired: it's a `Shell` in the air, an `Explosion` where it lands.
//! A weapon that fires in salvos (a rocket truck's) reloads after each (`salvos`).
//! A weapon that reaches the air fires at the aircraft its side tracks before anything on
//! the ground (`anti_air`, plan M18).
//! `explode` turns blasts into hits.

mod anti_air;
mod channel;
mod fire;
mod hit_chance;
mod mines;
mod mounts;
mod salvos;
mod shot;
mod targets;

pub use hit_chance::{MAX_CHANCE, hit_chance};
pub use mines::mines;
pub use salvos::Launcher;
pub use shot::{Shot, ShotOut, shoot};
pub use targets::MAX_CANDIDATES;

use slotmap::SecondaryMap;

use crate::air::Air;
use crate::content::Content;
use crate::core::clock::Tick;
use crate::core::events::{
    AirHit, Blast, BlastArea, Cause, Collapse, EventQueue, Explosion, Fired, Hit,
};
use crate::core::ids::{AgentId, AircraftId, SquadId, WeaponDefId};
use crate::core::math::{Scalar, Vec2};
use crate::core::rng::Rng;
use crate::core::spatial::SpatialHash;
use crate::forces::{Forces, Rosters, Side, SquadRef};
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
    /// Fires at the aircraft at `next_shot`, if it's still in reach then (plan M18).
    Tracking {
        aircraft: AircraftId,
        next_shot: Tick,
    },
}

/// A lobbed shell in the air: it bursts at `at` (where it was aimed) at `lands_at`, with its
/// weapon's blast.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shell {
    pub at: Vec2,
    pub lands_at: Tick,
    pub weapon: WeaponDefId,
    pub side: Side,
}

#[derive(Clone, Debug, Default)]
pub struct Combat {
    aims: SecondaryMap<AgentId, Aim>,
    /// Per squad, its candidate enemy squads, best first.
    candidates: SecondaryMap<SquadId, Vec<SquadId>>,
    /// Lobbed shells not yet landed, in the order they were fired.
    shells: Vec<Shell>,
    /// Per soldier whose weapon is set up or being set up (a mortar), the tick it's ready.
    mounts: SecondaryMap<AgentId, Tick>,
    /// Per gunner of a weapon that fires in salvos (a rocket truck), where his salvo stands.
    launchers: SecondaryMap<AgentId, Launcher>,
}

impl Combat {
    pub fn aim(&self, agent: AgentId) -> Option<Aim> {
        self.aims.get(agent).copied()
    }

    pub fn candidates(&self, squad: SquadId) -> &[SquadId] {
        self.candidates.get(squad).map_or(&[], Vec::as_slice)
    }

    /// Whether `me` is aimed at `target` while his squad's first candidate ranks above
    /// target's squad: of the kind his weapon prefers when the target isn't, or, for a weapon
    /// that picks the valuable, worth more. He looks for a better one when his shot comes
    /// due, and a seated soldier moves to the wall facing it.
    pub fn distracted(
        &self,
        me: &crate::forces::Agent,
        target: AgentId,
        forces: &Forces,
        content: &Content,
    ) -> bool {
        let Some(squad) = forces.squads.get(me.squad) else {
            return false;
        };
        let weapon = content.weapon_of(squad.unit);
        let aimed = forces.agents.get(target).map(|t| t.squad);
        let first = self.candidates(me.squad).first().copied();
        matches!((aimed, first), (Some(a), Some(f)) if Combat::ranks_above(weapon, f, a, forces, content))
    }

    /// Whether `weapon` fires at squad `a` before squad `b` whatever their distance: `a` is of
    /// the kind it prefers and `b` isn't, or, both alike, `a` is worth more to a weapon that
    /// picks the valuable (`targets::rank`'s order without the distance).
    pub(crate) fn ranks_above(
        weapon: &crate::content::Weapon,
        a: SquadId,
        b: SquadId,
        forces: &Forces,
        content: &Content,
    ) -> bool {
        let key = |s: SquadId| {
            forces.squads.get(s).map(|s| {
                let unit = content.unit(s.unit);
                (!weapon.prefers(unit), targets::worth(weapon, unit))
            })
        };
        matches!((key(a), key(b)), (Some(ka), Some(kb)) if ka < kb)
    }

    #[cfg(test)]
    pub fn aim_for_test(&mut self, agent: AgentId, aim: Aim) {
        self.aims.insert(agent, aim);
    }

    #[cfg(test)]
    pub fn launcher_for_test(&mut self, agent: AgentId, launcher: Launcher) {
        self.launchers.insert(agent, launcher);
    }

    #[cfg(test)]
    pub fn mount_for_test(&mut self, agent: AgentId, ready_at: Tick) {
        self.mounts.insert(agent, ready_at);
    }

    /// Every aim, in agent slot order (for the state hash).
    pub fn aims(&self) -> impl Iterator<Item = (AgentId, &Aim)> {
        self.aims.iter()
    }

    /// When `agent`'s weapon is (or will be) set up, if he has one set up or setting up.
    pub fn mount(&self, agent: AgentId) -> Option<Tick> {
        self.mounts.get(agent).copied()
    }

    /// When `agent`'s reload started and when it ends, if he's reloading his salvo at `clock`.
    pub fn reloading(&self, agent: AgentId, clock: Tick) -> Option<(Tick, Tick)> {
        salvos::reloading(&self.launchers, agent, clock)
    }

    /// Every launcher, in agent slot order (for the state hash).
    pub fn launchers(&self) -> impl Iterator<Item = (AgentId, Launcher)> + '_ {
        self.launchers.iter().map(|(id, l)| (id, *l))
    }

    /// Every mount, in agent slot order (for the state hash).
    pub fn mounts(&self) -> impl Iterator<Item = (AgentId, Tick)> + '_ {
        self.mounts.iter().map(|(id, t)| (id, *t))
    }

    /// The lobbed shells in the air, in the order they were fired.
    pub fn shells(&self) -> &[Shell] {
        &self.shells
    }

    /// Every squad's candidates, in squad slot order (for the state hash).
    pub fn all_candidates(&self) -> impl Iterator<Item = (SquadId, &[SquadId])> {
        self.candidates.iter().map(|(id, c)| (id, c.as_slice()))
    }
}

/// One tick of fire: land the shells due, forget the dead, let the squads due for it rank
/// their candidates, then let every soldier aim or fire, in store order (so rng draws are in
/// a fixed order).
#[allow(clippy::too_many_arguments)] // the stores firing reads, spelled out (architecture §3)
pub fn fire(
    combat: &mut Combat,
    forces: &Forces,
    rosters: &Rosters,
    map: &Map,
    vision: &Vision,
    air: &Air,
    content: &Content,
    clock: Tick,
    rng: &mut Rng,
    hits: &mut EventQueue<Hit>,
    air_hits: &mut EventQueue<AirHit>,
    fired: &mut EventQueue<Fired>,
    explosions: &mut EventQueue<Explosion>,
    out: &mut EventQueue<PresentationEvent>,
) {
    land(&mut combat.shells, content, clock, explosions);
    combat.aims.retain(|id, _| forces.agents.get(id).is_some());
    combat
        .mounts
        .retain(|id, _| forces.agents.get(id).is_some());
    combat
        .launchers
        .retain(|id, _| forces.agents.get(id).is_some());
    combat
        .candidates
        .retain(|id, _| forces.squads.get(id).is_some());

    let radars = if air.is_empty() {
        Vec::new()
    } else {
        crate::vision::radars(map, content)
    };
    let field = fire::Field {
        forces,
        rosters,
        map,
        vision,
        air,
        radars: &radars,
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

    let mut lobbed = Vec::new();
    // Lent to the soldiers for the tick: `soldier` reads the rest of `combat` meanwhile.
    let mut launchers = std::mem::take(&mut combat.launchers);
    let mut out = fire::Out {
        rng,
        hits,
        air_hits,
        fired,
        explosions,
        shells: &mut lobbed,
        launchers: &mut launchers,
        events: out,
    };
    for (id, agent) in forces.agents.iter() {
        let aim = combat
            .aims
            .get(id)
            .copied()
            .unwrap_or(Aim::Searching { next_scan: clock });
        let set_up = mounts::mount(&mut combat.mounts, &field, id, agent);
        let next = fire::soldier(combat, &field, &mut out, id, agent, aim, set_up);
        combat.aims.insert(id, next);
    }
    combat.launchers = launchers;
    combat.shells.append(&mut lobbed);
}

/// Every shell due by `clock` bursts where it was aimed, with its weapon's blast, in the
/// order they were fired; the rest stay in the air.
fn land(
    shells: &mut Vec<Shell>,
    content: &Content,
    clock: Tick,
    explosions: &mut EventQueue<Explosion>,
) {
    shells.retain(|s| {
        if s.lands_at > clock {
            return true;
        }
        if let Some(b) = content.weapon(s.weapon).blast {
            explosions.push(Explosion {
                area: BlastArea::Circle {
                    at: s.at,
                    radius: b.radius,
                },
                damage: b.damage,
                suppression: b.suppression,
                structure_damage: 0.0,
                from: Blast::Weapon {
                    weapon: s.weapon.0,
                    side: s.side,
                },
            });
        }
        false
    });
}

/// Each blast hits every agent in its area once, friend or foe (positions from the start of
/// the tick, as in the spatial hash), with its damage and suppression × (1 − the
/// `blastCover` of the ground he stands on), so a building's walls shield its garrison; it
/// is shown as an `Explosion` (a rectangle as the circle around it). One that lands in a
/// trench also runs along it (`channel`). Then each collapse
/// kills everyone inside the building that came down.
pub fn explode(
    spatial: &SpatialHash,
    map: &Map,
    content: &Content,
    explosions: &EventQueue<Explosion>,
    collapses: &EventQueue<Collapse>,
    hits: &mut EventQueue<Hit>,
    out: &mut EventQueue<PresentationEvent>,
) {
    let rules = content.combat();
    for e in explosions {
        let (at, radius) = e.area.circle();
        spatial.for_each_within(at, radius, |entry| {
            if !e.area.contains(entry.pos) {
                return;
            }
            let shield = map
                .ground_kind_at(entry.pos)
                .map_or(0.0, |k| rules.blast_cover(k));
            hits.push(Hit {
                target: entry.id,
                source: Cause::Blast { from: e.from },
                damage: e.damage * (1.0 - shield),
                suppression: e.suppression * (1.0 - shield),
            });
        });
        out.push(PresentationEvent::Explosion {
            at,
            radius,
            from: e.from,
        });
        channel::channel(e, map, content, spatial, hits, out);
    }
    for c in collapses {
        let inside = BlastArea::Rect {
            min: c.min,
            max: c.max,
        };
        let (at, radius) = inside.circle();
        spatial.for_each_within(at, radius, |entry| {
            if inside.contains(entry.pos) {
                hits.push(Hit {
                    target: entry.id,
                    source: Cause::Blast {
                        from: Blast::Demolition,
                    },
                    damage: Scalar::MAX,
                    suppression: 1.0,
                });
            }
        });
    }
}

#[cfg(test)]
mod tests;
