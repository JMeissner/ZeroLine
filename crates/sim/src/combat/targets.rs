//! Which enemy squads a squad fires at: up to `MAX_CANDIDATES`, best first.

use crate::combat::fire::Field;
use crate::content::{Content, Picks, Unit, Weapon};
use crate::core::ids::SquadId;
use crate::core::math::Scalar;
use crate::forces::{Roster, Squad};
use crate::map::{GroundKind, Map};

pub const MAX_CANDIDATES: usize = 3;

/// The enemy squads `squad` can fire at, best first: those its weapon can hurt, with at
/// least one member its side sees (beyond a mortar's minimum range and within an emplaced
/// gun's traverse), within range (centroid distance minus both squads' extents). A mortar
/// passes over a squad its own side is close to (`danger_close`). Every squad of the kind the weapon prefers comes before every other, each
/// group nearest first, or, for a weapon that picks the valuable, worth most per soldier
/// first (`Unit::value`) and then nearest; ties go by store order.
pub(super) fn rank(id: SquadId, squad: &Squad, f: &Field<'_>, into: &mut Vec<SquadId>) {
    let Field {
        forces,
        rosters,
        map,
        vision,
        content,
        ..
    } = *f;
    into.clear();
    let Some(me) = rosters.get(id) else {
        return;
    };
    let mine = content.unit(squad.unit);
    let weapon = content.weapon(mine.weapon);
    // One that fires only at aircraft has nothing to rank on the ground (plan M18).
    if !weapon.targets.ground() {
        return;
    }
    let range = weapon.range * range_bonus(map, content, me.eye);
    let min_range = weapon.trajectory.min_range();
    // An emplaced squad faces where its gun points (its first soldier's heading).
    let heading = me
        .members
        .first()
        .and_then(|&m| forces.agents.get(m))
        .map_or(0.0, |a| a.heading);
    let mut best: Vec<((bool, Scalar, Scalar), SquadId)> = Vec::with_capacity(MAX_CANDIDATES + 1);
    for (eid, enemy) in forces.squads.iter() {
        if enemy.side == squad.side {
            continue;
        }
        let unit = content.unit(enemy.unit);
        if !weapon.hurts(unit) {
            continue;
        }
        let Some(them) = rosters.get(eid) else {
            continue;
        };
        let gap = (them.centroid - me.centroid).length() - them.extent - me.extent;
        if gap > range {
            continue;
        }
        let seen = them.members.iter().any(|&m| {
            forces.agents.get(m).is_some_and(|a| {
                let toward = a.pos - me.eye;
                vision.sees(squad.side, a.pos)
                    && toward.length() >= min_range
                    && mine.mobility.bears(heading, toward)
            })
        });
        if !seen {
            continue;
        }
        if !weapon.trajectory.needs_line() && danger_close(squad, &them, weapon, f) {
            continue;
        }
        // Not preferred sorts last (`false < true`).
        let score = (!weapon.prefers(unit), worth(weapon, unit), gap.max(0.0));
        let at = best.partition_point(|(s, _)| *s <= score);
        if at < MAX_CANDIDATES {
            best.insert(at, (score, eid));
            best.truncate(MAX_CANDIDATES);
        }
    }
    into.extend(best.iter().map(|(_, id)| *id));
}

/// Whether a squad of `squad`'s side stands within reach of a shell of `weapon` that lands
/// among `them` (its blast radius plus its scatter, from both squads' edges).
fn danger_close(squad: &Squad, them: &Roster<'_>, weapon: &Weapon, f: &Field<'_>) -> bool {
    let reach = weapon.blast.map_or(0.0, |b| b.radius + b.scatter);
    f.forces.squads.iter().any(|(id, own)| {
        own.side == squad.side
            && f.rosters.get(id).is_some_and(|r| {
                (r.centroid - them.centroid).length() - r.extent - them.extent < reach
            })
    })
}

/// How `weapon` orders squads of `unit` before distance: more valuable first (lower sorts
/// first) for a weapon that picks the valuable, all alike for one that picks the nearest.
pub(super) fn worth(weapon: &Weapon, unit: &Unit) -> Scalar {
    match weapon.picks {
        Picks::Nearest => 0.0,
        Picks::Valuable => -unit.value(),
    }
}

/// The factor on weapon range for a soldier standing at `pos` (a hill extends it).
pub fn range_bonus(map: &Map, content: &Content, pos: crate::core::math::Vec2) -> Scalar {
    if map.ground_kind_at(pos) == Some(GroundKind::Hill) {
        content.combat().hill.range
    } else {
        1.0
    }
}
