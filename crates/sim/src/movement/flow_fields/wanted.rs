//! Which fine fields a tick wants: where each route's squads stand, and ahead of them.

use std::collections::{BTreeMap, BTreeSet};

use slotmap::SecondaryMap;

use crate::content::Content;
use crate::core::ids::SquadId;
use crate::core::math::Vec2;
use crate::forces::{Forces, PerSide};
use crate::movement::chunks::{ChunkId, Chunks};
use crate::movement::crossings::Crossings;
use crate::movement::flow_fields::{FieldKey, Fine, Ground, key_of};
use crate::movement::route::Route;

/// How many squads need each route, and the chunks their soldiers stand in (sorted).
pub(super) fn standing(
    forces: &Forces,
    g: &Ground<'_>,
    content: &Content,
    home: &PerSide<Vec2>,
    chunks: &Chunks,
) -> (BTreeMap<FieldKey, u32>, Vec<Fine>) {
    let mut needed: BTreeMap<FieldKey, u32> = BTreeMap::new();
    let mut keys: SecondaryMap<SquadId, FieldKey> = SecondaryMap::new();
    for (id, squad) in forces.squads.iter() {
        if let Some(key) = key_of(squad, home, g.zones, content, g.map) {
            *needed.entry(key).or_default() += 1;
            keys.insert(id, key);
        }
    }
    let mut standing: Vec<Fine> = Vec::new();
    for (_, a) in forces.agents.iter() {
        if let Some(&key) = keys.get(a.squad)
            && let Some(cell) = g.map.cell_at(a.pos)
        {
            let fine = (key, chunks.of(cell));
            // A squad's soldiers are mostly next to each other in the store.
            if standing.last() != Some(&fine) {
                standing.push(fine);
            }
        }
    }
    standing.sort_unstable();
    standing.dedup();
    (needed, standing)
}

/// The chunks the standing ones lead into, and the goals', but not the standing ones
/// (sorted).
pub(super) fn ahead(
    routes: &BTreeMap<FieldKey, Route>,
    crossings: &[Crossings],
    standing: &[Fine],
) -> Vec<Fine> {
    let mut ahead: Vec<Fine> = Vec::new();
    for &(key, chunk) in standing {
        let Some(route) = routes.get(&key) else {
            continue;
        };
        let c = &crossings[key.class.index()];
        ahead.extend(route.onward(chunk, c).into_iter().map(|n| (key, n)));
        ahead.extend(route.goal_chunks().iter().map(|&n| (key, n)));
    }
    ahead.sort_unstable();
    ahead.dedup();
    ahead.retain(|f| standing.binary_search(f).is_err());
    ahead
}

/// Drops the fine fields no squad stands in or heads into.
pub(super) fn drop_unwanted(
    routes: &mut BTreeMap<FieldKey, Route>,
    wanted: &impl Fn(&Fine) -> bool,
) {
    for (&key, route) in routes.iter_mut() {
        let unwanted: Vec<ChunkId> = route
            .built()
            .iter()
            .copied()
            .filter(|&c| !wanted(&(key, c)))
            .collect();
        for chunk in unwanted {
            route.drop_fine(chunk);
        }
    }
}

/// The first of `among` (sorted) whose route has no fine field there yet.
pub(super) fn first_missing(routes: &BTreeMap<FieldKey, Route>, among: &[Fine]) -> Option<Fine> {
    among
        .iter()
        .copied()
        .find(|(k, c)| routes.get(k).is_some_and(|r| r.fine(*c).is_none()))
}

/// The stale fine field of `among` (sorted) whose route most squads need; ties in order.
pub(super) fn most_used(
    stale: &BTreeSet<Fine>,
    among: &[Fine],
    needed: &BTreeMap<FieldKey, u32>,
) -> Option<Fine> {
    stale
        .iter()
        .copied()
        .filter(|f| among.binary_search(f).is_ok())
        .min_by_key(|f| (std::cmp::Reverse(needed[&f.0]), *f))
}
