//! One shot at someone on the ground, whoever fires it: a soldier (`fire`) or a gunship from
//! the air (`air::patrol`, plan M22). The target's cover (plus `proneCover` if he's pinned,
//! and his shield if he's an emplaced gun and the shot comes from in front of it) lowers both
//! the hit chance and the suppression the shot causes. It's a `Hit` (0 damage on a miss) and a
//! `Shot`; a shell that bursts is also an `Explosion`, at its target on a hit and within the
//! weapon's `scatter` of it on a miss.

use crate::combat::hit_chance::hit_chance;
use crate::content::Content;
use crate::core::events::{Blast, BlastArea, Cause, EventQueue, Explosion, Hit};
use crate::core::ids::{AgentId, WeaponDefId};
use crate::core::math::{Scalar, Vec2};
use crate::core::rng::Rng;
use crate::forces::{Forces, Side};
use crate::map::Map;
use crate::output::PresentationEvent;

/// Who fires: from where, with what, and what unsteadies him.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub side: Side,
    pub weapon: WeaponDefId,
    pub from: Vec2,
    /// To the target, m (from the air, the slant range).
    pub distance: Scalar,
    pub suppression: Scalar,
    pub moving: bool,
}

/// Where a shot goes.
pub struct ShotOut<'a> {
    pub rng: &'a mut Rng,
    pub hits: &'a mut EventQueue<Hit>,
    pub explosions: &'a mut EventQueue<Explosion>,
    pub events: &'a mut EventQueue<PresentationEvent>,
}

/// Fires `shot` at `target`, who must be alive.
pub fn shoot(
    shot: &Shot,
    target: AgentId,
    forces: &Forces,
    map: &Map,
    content: &Content,
    out: &mut ShotOut<'_>,
) {
    let weapon = content.weapon(shot.weapon);
    let rules = content.combat();
    let t = forces.agents.get(target).expect("validated target");
    let mut cover = map
        .ground_kind_at(t.pos)
        .map_or(0.0, |k| rules.cover(k, weapon.calibre));
    if rules.pinned(t.suppression) {
        cover += rules.suppression.prone_cover;
    }
    if let Some(them) = forces.squads.get(t.squad) {
        cover += content
            .unit(them.unit)
            .mobility
            .shield(t.heading, shot.from - t.pos);
    }
    let p = hit_chance(
        weapon,
        shot.distance,
        cover,
        shot.suppression,
        shot.moving,
        rules,
    );
    let hit = out.rng.chance(p);
    // Cover is harder to hit and harder to rattle: walls and trees stop the near misses
    // too (and a ford, exposed, rattles more).
    out.hits.push(Hit {
        target,
        source: Cause::Weapon {
            weapon: shot.weapon.0,
        },
        damage: if hit { weapon.damage } else { 0.0 },
        suppression: weapon.suppression * (1.0 - cover).max(0.0),
    });
    // A shell bursts where it lands: at the target, or off it on a miss (only weapons that
    // burst draw for that, so the others' rolls are as they were).
    let lands = match weapon.blast {
        Some(b) => {
            let at = if hit {
                t.pos
            } else {
                let off = Vec2::from_angle(out.rng.angle()) * out.rng.range_f32(0.0, b.scatter);
                t.pos + off
            };
            out.explosions.push(Explosion {
                area: BlastArea::Circle {
                    at,
                    radius: b.radius,
                },
                damage: b.damage,
                suppression: b.suppression,
                structure_damage: 0.0,
                from: Blast::Weapon {
                    weapon: shot.weapon.0,
                    side: shot.side,
                },
            });
            at
        }
        None => t.pos,
    };
    out.events.push(PresentationEvent::Shot {
        from: shot.from,
        to: lands,
        weapon: shot.weapon.0,
        side: shot.side,
        hit,
    });
}
