//! Where a `largest` impact lands (plan M20): picked when it lands, from what the caster's
//! side sees in the zone. The heaviest vehicle (armor, then its kind's health), else the
//! densest group of soldiers, else the zone's center. Derived, never stored: the snapshot's
//! `incoming` asks the same question and gets the same answer.

use crate::content::{Content, Quarry, Unit};
use crate::core::math::{Scalar, Vec2};
use crate::forces::{Forces, Side};
use crate::vision::Vision;

/// A body larger than this (radius, m) is a vehicle or a gun, not a soldier (0.4 m).
pub const VEHICLE_RADIUS: Scalar = 1.0;

/// What a strike can see when its impact lands: the forces and each side's fog (last
/// tick's, as the commander sees it).
#[derive(Clone, Copy)]
pub struct Sighting<'a> {
    pub forces: &'a Forces,
    pub vision: &'a Vision,
    pub content: &'a Content,
}

/// Whether a unit's bodies are vehicles (or guns) rather than soldiers.
pub fn vehicle(unit: &Unit) -> bool {
    unit.radius > VEHICLE_RADIUS
}

/// Where `side`'s impact of `blast` m radius aimed at the largest `quarry` in the disc of
/// `radius` m round `center` lands: on the heaviest seen enemy vehicle; else (unless it
/// takes vehicles only) on the middle of the densest seen group of enemy soldiers; else on
/// the center.
pub fn pick(
    seen: &Sighting<'_>,
    side: Side,
    center: Vec2,
    radius: Scalar,
    quarry: Quarry,
    blast: Scalar,
) -> Vec2 {
    let r2 = radius * radius;
    let content = seen.content;
    let enemies = seen.forces.agents.iter().filter_map(|(_, a)| {
        let squad = seen.forces.squads.get(a.squad)?;
        let inside = squad.side != side
            && (a.pos - center).length_squared() <= r2
            && seen.vision.sees(side, a.pos);
        inside.then(|| (a.pos, content.unit(squad.unit)))
    });
    let mut heaviest: Option<(Vec2, (u8, Scalar))> = None;
    let mut soldiers: Vec<Vec2> = Vec::new();
    for (pos, unit) in enemies {
        if vehicle(unit) {
            let weight = (unit.armor, unit.health);
            if heaviest.is_none_or(|(_, w)| heavier(weight, w)) {
                heaviest = Some((pos, weight));
            }
        } else {
            soldiers.push(pos);
        }
    }
    if let Some((at, _)) = heaviest {
        return at;
    }
    match quarry {
        Quarry::Vehicles => center,
        Quarry::Any => densest(&soldiers, blast).unwrap_or(center),
    }
}

/// Whether `a` (armor, health) is heavier than `b`.
fn heavier(a: (u8, Scalar), b: (u8, Scalar)) -> bool {
    a.0 > b.0 || (a.0 == b.0 && a.1 > b.1)
}

/// The middle of the soldiers within `blast` m of the one who has the most of them (the
/// first on a tie); none without soldiers.
#[allow(clippy::cast_precision_loss)] // a few hundred soldiers at most
fn densest(soldiers: &[Vec2], blast: Scalar) -> Option<Vec2> {
    let b2 = blast * blast;
    let near = |p: Vec2| {
        soldiers
            .iter()
            .filter(move |q| (**q - p).length_squared() <= b2)
    };
    let mut best: Option<(Vec2, usize)> = None;
    for &p in soldiers {
        let n = near(p).count();
        if best.is_none_or(|(_, m)| n > m) {
            best = Some((p, n));
        }
    }
    let (p, n) = best?;
    let sum = near(p).fold(Vec2::ZERO, |s, q| s + *q);
    Some(sum / n.max(1) as Scalar)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::math::vec2;
    use crate::forces::SquadOrder;
    use crate::testing::{TestMap, TestWorld};
    use crate::world::World;

    /// A 200 × 200 m open map, the attacker's soldiers and jeeps at the given points, seen
    /// by a defender's spotter at (100, 100) unless `hidden`.
    fn world(soldiers: &[Vec2], jeeps: &[Vec2]) -> World {
        let mut t = TestWorld::new().map(TestMap::open(100, 100)).squad(
            "soldier",
            Side::Defender,
            SquadOrder::Hold,
            &[vec2(100.0, 60.0)],
        );
        if !soldiers.is_empty() {
            t = t.squad("soldier", Side::Attacker, SquadOrder::Hold, soldiers);
        }
        for &j in jeeps {
            t = t.squad("jeep", Side::Attacker, SquadOrder::Hold, &[j]);
        }
        t.build()
    }

    fn largest(w: &World, quarry: Quarry) -> Vec2 {
        let seen = Sighting {
            forces: &w.forces,
            vision: &w.vision,
            content: &w.content,
        };
        pick(&seen, Side::Defender, vec2(100.0, 100.0), 40.0, quarry, 6.0)
    }

    #[test]
    fn a_seen_vehicle_wins_over_soldiers() {
        let w = world(
            &[vec2(90.0, 100.0), vec2(91.0, 100.0), vec2(92.0, 101.0)],
            &[vec2(115.0, 95.0)],
        );
        assert_eq!(largest(&w, Quarry::Any), vec2(115.0, 95.0));
        assert_eq!(largest(&w, Quarry::Vehicles), vec2(115.0, 95.0));
    }

    #[test]
    fn the_heaviest_vehicle_wins() {
        // Two jeeps of one kind: the first in agent order.
        let w = world(&[], &[vec2(90.0, 100.0), vec2(110.0, 100.0)]);
        assert_eq!(largest(&w, Quarry::Any), vec2(90.0, 100.0));
        // An armored kind outweighs the jeep, wherever it is in the order.
        let w = TestWorld::new()
            .map(TestMap::open(100, 100))
            .tune(|c| {
                let mut tank = c.units[1].clone();
                tank.id = "tank".into();
                tank.armor = 2;
                c.units.push(tank);
            })
            .squad(
                "soldier",
                Side::Defender,
                SquadOrder::Hold,
                &[vec2(100.0, 60.0)],
            )
            .squad(
                "jeep",
                Side::Attacker,
                SquadOrder::Hold,
                &[vec2(90.0, 100.0)],
            )
            .squad(
                "tank",
                Side::Attacker,
                SquadOrder::Hold,
                &[vec2(110.0, 100.0)],
            )
            .build();
        assert_eq!(largest(&w, Quarry::Vehicles), vec2(110.0, 100.0));
    }

    #[test]
    fn the_densest_group_of_soldiers_without_a_vehicle() {
        // Three close together, one alone nearer the center.
        let w = world(
            &[
                vec2(101.0, 101.0),
                vec2(120.0, 100.0),
                vec2(122.0, 100.0),
                vec2(121.0, 102.0),
            ],
            &[],
        );
        let at = largest(&w, Quarry::Any);
        assert!(
            (at - vec2(121.0, 100.0 + 2.0 / 3.0)).length() < 1e-3,
            "{at:?}"
        );
        // The guided bomb takes vehicles only: the center.
        assert_eq!(largest(&w, Quarry::Vehicles), vec2(100.0, 100.0));
    }

    #[test]
    fn only_what_is_seen_inside_the_zone_counts() {
        // A jeep outside the zone, and nothing else: the center.
        let w = world(&[], &[vec2(170.0, 100.0)]);
        assert_eq!(largest(&w, Quarry::Any), vec2(100.0, 100.0));
        // Own vehicles don't count.
        let own = TestWorld::new()
            .map(TestMap::open(100, 100))
            .squad(
                "jeep",
                Side::Defender,
                SquadOrder::Hold,
                &[vec2(100.0, 110.0)],
            )
            .build();
        assert_eq!(largest(&own, Quarry::Any), vec2(100.0, 100.0));
        // Unseen: no spotter of the defender's at all.
        let unseen = TestWorld::new()
            .map(TestMap::open(100, 100))
            .squad(
                "jeep",
                Side::Attacker,
                SquadOrder::Hold,
                &[vec2(100.0, 110.0)],
            )
            .build();
        assert_eq!(largest(&unseen, Quarry::Any), vec2(100.0, 100.0));
    }
}
