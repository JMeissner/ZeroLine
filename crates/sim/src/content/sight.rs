//! Seeing and shooting through ground: the combat rules' `sight` table and `shortSight`.

use crate::content::defs::{CombatDef, Sight};
use crate::core::math::Scalar;
use crate::map::GroundKind;

#[derive(Clone, Debug, PartialEq)]
pub struct SightRules {
    by_ground: [Sight; GroundKind::COUNT],
    /// How far one sees through `Short` ground, m.
    pub short: Scalar,
}

impl SightRules {
    pub fn new(def: &CombatDef) -> SightRules {
        SightRules {
            by_ground: GroundKind::ALL.map(|k| def.sight.get(k)),
            short: def.short_sight,
        }
    }

    pub fn of(&self, kind: GroundKind) -> Sight {
        self.by_ground[kind.index()]
    }

    /// Whether ground of `kind` between two points `distance` m apart hides one from the
    /// other.
    #[inline]
    pub fn hides(&self, kind: GroundKind, distance: Scalar) -> bool {
        match self.of(kind) {
            Sight::Clear => false,
            Sight::Short => distance > self.short,
            Sight::Blocked => true,
        }
    }
}
