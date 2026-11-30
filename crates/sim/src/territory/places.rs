//! Where squads go and come from, by territory (plan M7, Decisions 4 and 6).
//!
//! - **The rally pick:** a shaken squad runs to the rally point nearest its centroid among
//!   the sectors its side holds that are safe (no enemy in them); with none, home.
//! - **Forward sectors:** a sector the attacker took (not one of its starting sectors),
//!   held for `establish`, with no defender in it, and supplied. Waves may arrive there.
//! - **Arrival:** a wave group arrives at its entry, or at the rally point of the forward
//!   sector nearest its target if that's nearer than the entry.

use crate::content::Content;
use crate::core::clock::Tick;
use crate::core::ids::SectorId;
use crate::core::math::Vec2;
use crate::forces::Side;
use crate::map::Map;
use crate::territory::Territory;

/// Where a shaken squad runs: a sector's rally point, or its side's home.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rally {
    Sector(SectorId),
    Home,
}

/// The rally point nearest `from` among the safe sectors `side` holds (ties: the lower
/// sector ID); `Home` when there's none.
pub fn rally_pick(territory: &Territory, map: &Map, side: Side, from: Vec2) -> Rally {
    map.sectors
        .iter()
        .map(|(id, _)| id)
        .filter(|&s| territory.holder(s) == side && territory.safe(s, side))
        .map(|s| (s, (map.rally_point(s) - from).length_squared()))
        // `min_by` keeps the first of equal elements: the lower ID.
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(Rally::Home, |(s, _)| Rally::Sector(s))
}

/// Per sector: whether it's a forward sector of the attacker. `supplied` is
/// `Territory::supplied`'s answer.
pub fn forward(
    territory: &Territory,
    supplied: &[bool],
    content: &Content,
    clock: Tick,
) -> Vec<bool> {
    let establish = content.territory().establish;
    territory
        .controls()
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let s = SectorId(u16::try_from(i).expect("sectors fit in u16"));
            c.holder == Side::Attacker
                && !territory.starting(s, Side::Attacker)
                && clock >= c.since + establish
                && territory.presence(s).defender == 0
                && supplied[i]
        })
        .collect()
}

/// Where a wave group from `entry` with its order's target `to` arrives: the rally point
/// of the forward sector nearest `to`, if that's nearer to it than the entry; else the
/// entry.
pub fn arrival(map: &Map, forward: &[bool], entry: Vec2, to: Vec2) -> Vec2 {
    let nearest = map
        .rally_points()
        .iter()
        .zip(forward)
        .filter(|(_, f)| **f)
        .map(|(r, _)| r.at)
        .min_by(|a, b| {
            (*a - to)
                .length_squared()
                .total_cmp(&(*b - to).length_squared())
        });
    match nearest {
        Some(at) if (at - to).length_squared() < (entry - to).length_squared() => at,
        _ => entry,
    }
}
