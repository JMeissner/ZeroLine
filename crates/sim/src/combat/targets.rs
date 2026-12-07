//! Which enemy squads a squad fires at: up to `MAX_CANDIDATES`, best first.

use crate::combat::fire::Field;
use crate::content::{Content, Picks, Unit, Weapon};
use crate::core::ids::SquadId;
use crate::core::math::Scalar;
use crate::forces::Squad;
use crate::map::{GroundKind, Map};

pub const MAX_CANDIDATES: usize = 3;

/// The enemy squads `squad` can fire at, best first: those its weapon can hurt, with at
/// least one member its side sees, within range (centroid distance minus both squads'
/// extents). Every squad of the kind the weapon prefers comes before every other, each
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
    let weapon = content.weapon_of(squad.unit);
    let range = weapon.range * range_bonus(map, content, me.eye);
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
            forces
                .agents
                .get(m)
                .is_some_and(|a| vision.sees(squad.side, a.pos))
        });
        if !seen {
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
