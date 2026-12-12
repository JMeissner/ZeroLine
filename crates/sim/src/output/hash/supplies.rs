//! Hashing M24's state: each side's Supplies, and the mission's command post and rules.

use crate::core::hash::Fnv1a;
use crate::forces::Side;
use crate::mission::Mission;
use crate::supplies::Supplies;

/// Each side's stock, what it earned and spent, its fraction of a bounty, and when it last
/// bought each unit.
pub(super) fn hash_supplies(h: &mut Fnv1a, s: &Supplies) {
    for side in Side::BOTH {
        h.u32(s.stock(side))
            .u32(s.earned(side))
            .u32(s.spent(side))
            .f32(s.toward(side));
        for (unit, at) in s.recruits(side) {
            h.u16(unit.0).u32(at.0);
        }
        h.u8(0xff);
    }
}

/// Where the command post stands, the limits on units and the rules for Supplies.
pub(super) fn hash_mission(h: &mut Fnv1a, m: &Mission) {
    match m.command_post {
        Some(post) => {
            let b = post.footprint.bounds();
            h.u8(1)
                .u16(post.def.0)
                .u8(post.side as u8)
                .u32(b.min.x)
                .u32(b.min.y)
        }
        None => h.u8(0),
    };
    for &(unit, most) in &m.unit_limits {
        h.u16(unit.0).u32(most);
    }
    h.f32(m.supplies.bounty);
    for side in Side::BOTH {
        h.u32(m.supplies.start.get(side))
            .u32(m.supplies.max_squads.get(side));
    }
}
