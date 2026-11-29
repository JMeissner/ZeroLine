//! Firing: each soldier aims at a member of one of his squad's candidate squads and fires
//! when his weapon is ready. Every shot is a `Hit` (0 damage on a miss) and a `Shot`. The
//! target's cover (plus `proneCover` if he's pinned) lowers both the hit chance and the
//! suppression the shot causes.

use crate::combat::hit_chance::hit_chance;
use crate::combat::targets::range_bonus;
use crate::combat::{Aim, Combat};
use crate::content::Content;
use crate::core::clock::{Duration, Tick};
use crate::core::events::{EventQueue, Hit, HitSource};
use crate::core::ids::AgentId;
use crate::core::math::Scalar;
use crate::core::rng::Rng;
use crate::forces::{Agent, Forces, Rosters};
use crate::map::Map;
use crate::output::PresentationEvent;
use crate::vision::{Vision, line_clear};

/// How many members a searching soldier tries per scan.
const TRIES: u32 = 3;
/// The spread of the time between shots, so volleys don't sync.
const JITTER: (Scalar, Scalar) = (0.85, 1.15);

/// What firing and target choice read.
#[derive(Clone, Copy)]
pub(super) struct Field<'a> {
    pub forces: &'a Forces,
    pub rosters: &'a Rosters,
    pub map: &'a Map,
    pub vision: &'a Vision,
    pub content: &'a Content,
    pub clock: Tick,
}

/// Where firing writes.
pub(super) struct Out<'a> {
    pub rng: &'a mut Rng,
    pub hits: &'a mut EventQueue<Hit>,
    pub events: &'a mut EventQueue<PresentationEvent>,
}

/// One soldier's tick: fire if his weapon is ready and his target still valid, find a new
/// target if he has none (or lost it), or keep waiting. A soldier who is pinned, or whose
/// squad is routed, keeps his head down: he drops his aim and starts no shot.
pub(super) fn soldier(
    combat: &Combat,
    f: &Field<'_>,
    out: &mut Out<'_>,
    id: AgentId,
    me: &Agent,
    aim: Aim,
) -> Aim {
    let routed = f
        .forces
        .squads
        .get(me.squad)
        .is_some_and(|s| s.state.routed());
    if routed || f.content.combat().pinned(me.suppression) {
        return Aim::Searching { next_scan: f.clock };
    }
    match aim {
        Aim::Engaging { next_shot, .. }
        | Aim::Searching {
            next_scan: next_shot,
        } if f.clock < next_shot => aim,
        Aim::Engaging { target, .. } => match valid(combat, f, me, target) {
            Some(distance) => shoot(f, out, id, me, target, distance),
            None => search(combat, f, out, me),
        },
        Aim::Searching { .. } => search(combat, f, out, me),
    }
}

/// Tries a few members of the squad's candidates; aims at the first one that's valid.
fn search(combat: &Combat, f: &Field<'_>, out: &mut Out<'_>, me: &Agent) -> Aim {
    let candidates = combat
        .candidates
        .get(me.squad)
        .map_or(&[][..], Vec::as_slice);
    if !candidates.is_empty() {
        for t in 0..TRIES {
            let squad = candidates[t as usize % candidates.len()];
            let Some(roster) = f.rosters.get(squad) else {
                continue;
            };
            #[allow(clippy::cast_possible_truncation)] // squads are at most 50 strong
            let member = roster.members[out.rng.below(roster.members.len() as u32) as usize];
            if valid(combat, f, me, member).is_some() {
                let weapon = f.content.weapon_of(unit_of(f, me));
                return Aim::Engaging {
                    target: member,
                    next_shot: f.clock + weapon.aim,
                };
            }
        }
    }
    Aim::Searching {
        next_scan: f.clock + f.content.combat().scan,
    }
}

/// The distance to `target` if `me` may fire at it: alive, in one of his squad's
/// candidates, in range, seen by his side, and with a clear line of fire.
fn valid(combat: &Combat, f: &Field<'_>, me: &Agent, target: AgentId) -> Option<Scalar> {
    let t = f.forces.agents.get(target)?;
    let candidates = combat.candidates.get(me.squad)?;
    if !candidates.contains(&t.squad) {
        return None;
    }
    let unit = unit_of(f, me);
    let side = f.forces.squads.get(me.squad)?.side;
    let range = f.content.weapon_of(unit).range * range_bonus(f.map, f.content, me.pos);
    let distance = (t.pos - me.pos).length();
    let clear = distance <= range
        && f.vision.sees(side, t.pos)
        && line_clear(
            f.map.ground(),
            f.content.combat().sight_blockers(),
            me.pos,
            t.pos,
        );
    clear.then_some(distance)
}

fn shoot(
    f: &Field<'_>,
    out: &mut Out<'_>,
    id: AgentId,
    me: &Agent,
    target: AgentId,
    distance: Scalar,
) -> Aim {
    let unit = unit_of(f, me);
    let weapon_id = f.content.unit(unit).weapon;
    let weapon = f.content.weapon(weapon_id);
    let rules = f.content.combat();
    let t = f.forces.agents.get(target).expect("validated target");
    let mut cover = f.map.ground_kind_at(t.pos).map_or(0.0, |k| rules.cover(k));
    if rules.pinned(t.suppression) {
        cover += rules.suppression.prone_cover;
    }
    let p = hit_chance(weapon, distance, cover, me.suppression, me.moving(), rules);
    let hit = out.rng.chance(p);
    // Cover is harder to hit and harder to rattle: walls and trees stop the near misses
    // too (and a ford, exposed, rattles more).
    out.hits.push(Hit {
        target,
        source: HitSource::Agent(id),
        damage: if hit { weapon.damage } else { 0.0 },
        suppression: weapon.suppression * (1.0 - cover).max(0.0),
    });
    let side = f.forces.squads.get(me.squad).expect("live squad").side;
    out.events.push(PresentationEvent::Shot {
        from: me.pos,
        to: t.pos,
        weapon: weapon_id.0,
        side,
        hit,
    });
    #[allow(clippy::cast_precision_loss)] // intervals are a few hundred ticks at most
    let gap = weapon.interval.0 as Scalar
        * (1.0 + rules.suppression.fire_rate * me.suppression)
        * out.rng.range_f32(JITTER.0, JITTER.1);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let gap = Duration(((gap + 0.5) as u32).max(1));
    Aim::Engaging {
        target,
        next_shot: f.clock + gap,
    }
}

fn unit_of(f: &Field<'_>, me: &Agent) -> crate::core::ids::UnitDefId {
    f.forces.squads.get(me.squad).expect("live squad").unit
}
