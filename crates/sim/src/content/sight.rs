//! Seeing and shooting through ground: the combat rules' `sight` table, `shortSight` and
//! `seeOut`.

use crate::content::defs::{CombatDef, Sight};
use crate::core::math::Scalar;
use crate::map::GroundKind;

#[derive(Clone, Debug, PartialEq)]
pub struct SightRules {
    by_ground: [Sight; GroundKind::COUNT],
    /// How far one sees through `Short` ground, m.
    pub short: Scalar,
    /// How far into `Short` ground one sees out from, m.
    pub see_out: Scalar,
}

impl SightRules {
    pub fn new(def: &CombatDef) -> SightRules {
        SightRules {
            by_ground: GroundKind::ALL.map(|k| def.sight.get(k)),
            short: def.short_sight,
            see_out: def.see_out,
        }
    }

    pub fn of(&self, kind: GroundKind) -> Sight {
        self.by_ground[kind.index()]
    }
}
