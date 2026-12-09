//! Support: what the soldiers around a squad do to its losses (`morale.support`). Friendly
//! squads that aren't shaken steady it, down to × `steady` at `full` soldiers; an enemy whose
//! soldiers (not routed) outnumber its side there shakes it, × enemies ÷ friends, up to
//! `outnumbered`. "Around" is every squad whose centroid is within `radius` of its own.
//!
//! Derived each tick from the squads and rosters, never stored. A column under shells keeps
//! going because the rest of the column is there; an attack whose friends die or run, in
//! front of a line that still stands, loses its nerve together.

use slotmap::SecondaryMap;

use crate::behavior::SquadState;
use crate::content::SupportDef;
use crate::core::ids::SquadId;
use crate::core::math::{Scalar, Vec2};
use crate::forces::{Rosters, Side, Squads};

/// One squad as its neighbours see it.
#[derive(Clone, Copy)]
struct Near {
    side: Side,
    at: Vec2,
    soldiers: Scalar,
    state: SquadState,
}

/// Each squad's loss factor: × `steady`…1 for its support, × 1…`outnumbered` for the odds.
#[allow(clippy::cast_precision_loss)] // soldier counts are small
pub fn factors(
    squads: &Squads,
    rosters: &Rosters,
    rules: &SupportDef,
) -> SecondaryMap<SquadId, Scalar> {
    let near: Vec<(SquadId, Near)> = squads
        .iter()
        .filter_map(|(id, s)| {
            let r = rosters.get(id)?;
            Some((
                id,
                Near {
                    side: s.side,
                    at: r.centroid,
                    soldiers: r.members.len() as Scalar,
                    state: s.state,
                },
            ))
        })
        .collect();
    let reach = rules.radius * rules.radius;
    let mut out = SecondaryMap::new();
    for &(id, me) in &near {
        let (mut friends, mut enemies) = (0.0, 0.0);
        for &(other, n) in &near {
            if other == id || (n.at - me.at).length_squared() > reach {
                continue;
            }
            if n.side == me.side {
                if !n.state.shaken() {
                    friends += n.soldiers;
                }
            } else if !n.state.routed() {
                enemies += n.soldiers;
            }
        }
        out.insert(id, factor(friends, me.soldiers, enemies, rules));
    }
    out
}

/// The loss factor of a squad of `own` soldiers with `friends` and `enemies` around it.
pub fn factor(friends: Scalar, own: Scalar, enemies: Scalar, rules: &SupportDef) -> Scalar {
    let support = (friends / rules.full).min(1.0);
    let steadied = 1.0 - (1.0 - rules.steady) * support;
    // A squad with a roster has at least one soldier: `own` ≥ 1.
    let odds = (enemies / (friends + own)).clamp(1.0, rules.outnumbered);
    steadied * odds
}
