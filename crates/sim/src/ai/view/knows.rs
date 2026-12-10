//! What the commander makes of what it sees and suffers (plan M17): the role of a unit,
//! from its public facts, and the enemy's strikes that land on its own soldiers. Fog-fair:
//! a strike counts only where its side has soldiers to feel it.

use crate::ai::picture::Role;
use crate::ai::view::CommanderView;
use crate::content::TargetDef;
use crate::core::clock::Tick;
use crate::core::ids::{AbilityDefId, UnitDefId};
use crate::core::math::{Scalar, Vec2};
use crate::map::GroundKind;

/// A weapon keeps ground under fire when its suppression per second reaches this: an MG's
/// 0.8, an HMG's 0.67; a rifle's is 0.02, an autocannon's 0.15.
const MG_SUPPRESSION_PER_SECOND: Scalar = 0.3;

/// How far outside a strike's area an own soldier still feels it, m.
const FELT: Scalar = 10.0;

/// An enemy strike that lands on the commander's soldiers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StruckBy {
    pub ability: AbilityDefId,
    /// Its center.
    pub at: Vec2,
    pub cast: Tick,
}

impl CommanderView<'_> {
    /// What `unit` is to the commander: armor, a weapon that picks armor, one that lobs, one
    /// that keeps ground under fire, or infantry.
    #[allow(clippy::cast_precision_loss)] // a weapon's interval in ticks is small
    pub fn role(&self, unit: UnitDefId) -> Role {
        let def = self.unit(unit);
        let weapon = self.src.content.weapon_of(unit);
        if def.armored() {
            Role::Armor
        } else if self.lobs(unit) {
            Role::Indirect
        } else if weapon.prefers == crate::content::Prefers::Armor {
            Role::AntiTank
        } else if weapon.suppression / weapon.interval.seconds().max(0.05)
            >= MG_SUPPRESSION_PER_SECOND
        {
            Role::Mg
        } else {
            Role::Infantry
        }
    }

    /// Whether `at` is in cover by the map's ground (a forest, a building, rubble): public,
    /// like the map itself.
    pub fn cover(&self, at: Vec2) -> bool {
        let map = self.src.map;
        map.cell_at(at).is_some_and(|c| {
            matches!(
                map.bare_ground(c),
                GroundKind::Forest | GroundKind::Building | GroundKind::Rubble
            )
        })
    }

    /// The enemy's strikes in flight that land within `FELT` of one of its own soldiers, in
    /// slot order.
    pub fn strikes_on_me(&self) -> Vec<StruckBy> {
        let side = self.src.side;
        let soldiers: Vec<Vec2> = self.own_soldiers().collect();
        self.src
            .abilities
            .strikes()
            .filter(|(_, s)| s.side != side)
            .filter_map(|(_, s)| {
                let def = self.src.content.ability(s.ability);
                let (from, to) = s.span(def);
                let reach = match def.target {
                    TargetDef::Area { radius } => radius,
                    TargetDef::Line { width, .. } => width / 2.0,
                } + FELT;
                soldiers
                    .iter()
                    .any(|&p| to_segment(p, from, to) <= reach)
                    .then(|| StruckBy {
                        ability: s.ability,
                        at: s.center(def),
                        cast: s.cast,
                    })
            })
            .collect()
    }
}

/// The distance from `p` to the segment `a`–`b`.
fn to_segment(p: Vec2, a: Vec2, b: Vec2) -> Scalar {
    let ab = b - a;
    let len2 = ab.length_squared();
    if len2 <= 0.0 {
        return (p - a).length();
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    (p - (a + ab * t)).length()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{TestWorld, commander_reads};

    #[test]
    fn roles_come_from_the_units_public_facts() {
        let w = TestWorld::shipped().build();
        let reads = commander_reads(&w);
        let view = reads.view();
        let role = |id: &str| view.role(w.content.unit_id(id).unwrap());
        assert_eq!(role("rifle_squad"), Role::Infantry);
        assert_eq!(role("assault_squad"), Role::Infantry);
        assert_eq!(role("mg_team"), Role::Mg);
        assert_eq!(role("humvee"), Role::Mg);
        assert_eq!(role("at_team"), Role::AntiTank);
        assert_eq!(role("at_gun"), Role::AntiTank);
        assert_eq!(role("tank"), Role::Armor);
        assert_eq!(role("apc"), Role::Armor);
        assert_eq!(role("mortar_team"), Role::Indirect);
        assert_eq!(role("rocket_truck"), Role::Indirect);
        assert_eq!(role("sniper_team"), Role::Infantry);
    }

    #[test]
    fn a_point_is_as_far_from_a_segment_as_from_its_nearest_point() {
        let (a, b) = (Vec2 { x: 0.0, y: 0.0 }, Vec2 { x: 10.0, y: 0.0 });
        assert!((to_segment(Vec2 { x: 5.0, y: 3.0 }, a, b) - 3.0).abs() < 1e-5);
        assert!((to_segment(Vec2 { x: -4.0, y: 3.0 }, a, b) - 5.0).abs() < 1e-5);
        assert!((to_segment(Vec2 { x: 3.0, y: 4.0 }, a, a) - 5.0).abs() < 1e-5);
    }
}
