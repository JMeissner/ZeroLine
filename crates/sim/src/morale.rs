//! Morale: one number per squad, 0–1, starting at 1. The only writer of squad `morale`.
//!
//! Each tick a squad loses morale for its dead (`casualty / squadSize`), for its mean
//! suppression (`suppression` per second at full suppression), and once for any friendly
//! squad that broke within `cascade.radius` of it this tick (`cascade.shock`). Losses are
//! divided by the unit's `nerve`, and × `garrison` while some of its soldiers sit in a
//! building, and × its support (`support.rs`): steadier among many friends, shakier where the
//! enemy outnumbers its side. While its mean suppression is below `calm` it recovers
//! `recovery` per second; a squad falling back or routed recovers only once it's out of the fight (no enemy squad
//! in its sights), so a broken squad runs before it rallies. Recovery is × `supply.supplied`
//! for a squad whose centroid stands in a sector its side holds and that's supplied, and ×
//! `supply.cut` anywhere else (an enemy sector, or an own sector that's cut off): supply
//! decides how fast a line recovers between attacks (plan M7, Decision 5).
//!
//! `behavior::update_squads` reads morale to change state, and pushes the `Broke` events
//! this reads later in the same tick: one writer each, and neither calls the other.

use slotmap::SecondaryMap;

use crate::behavior::{Stance, Stances};
use crate::combat::Combat;
use crate::content::Content;
use crate::core::events::{Broke, Death, EventQueue};
use crate::core::ids::SquadId;
use crate::core::math::Scalar;
use crate::forces::{Rosters, Squads};
use crate::map::Map;
use crate::territory::Territory;

#[allow(clippy::cast_precision_loss)] // squad sizes are at most 50
#[allow(clippy::too_many_arguments)] // the stores morale reads, spelled out
pub fn update(
    squads: &mut Squads,
    rosters: &Rosters,
    stances: &Stances,
    combat: &Combat,
    territory: &Territory,
    map: &Map,
    content: &Content,
    deaths: &EventQueue<Death>,
    broke: &EventQueue<Broke>,
) {
    let rules = content.behavior();
    let supply = content.territory();
    let supplied = territory.supplied(map);
    let support = support::factors(squads, rosters, &rules.support);
    let mut dead: SecondaryMap<SquadId, u32> = SecondaryMap::new();
    for d in deaths {
        if let Some(n) = dead.entry(d.squad) {
            *n.or_insert(0) += 1;
        }
    }
    let ids: Vec<SquadId> = squads.iter().map(|(id, _)| id).collect();
    for id in ids {
        let squad = squads.get(id).expect("listed above");
        let unit = content.unit(squad.unit);
        let roster = rosters.get(id);
        let suppression = roster.map_or(0.0, |r| r.suppression);
        let centroid = roster.map(|r| r.centroid);
        let shocked = centroid.is_some_and(|c| {
            broke.iter().any(|b| {
                b.squad != id && b.side == squad.side && (b.at - c).length() <= rules.cascade.radius
            })
        });
        let garrisoned = roster.is_some_and(|r| {
            r.members
                .iter()
                .any(|&m| matches!(stances.get(m), Stance::Seated { .. }))
        });
        let killed = dead.get(id).copied().unwrap_or(0) as Scalar;
        let mut loss = killed * rules.casualty / unit.squad_size as Scalar
            + suppression * rules.suppression
            + if shocked { rules.cascade.shock } else { 0.0 };
        loss /= unit.nerve;
        if garrisoned {
            loss *= rules.garrison;
        }
        loss *= support.get(id).copied().unwrap_or(1.0);
        let fighting = squad.state.shaken() && !combat.candidates(id).is_empty();
        let in_supply = centroid.is_some_and(|c| {
            let sector = map.sectors.sector_at(c);
            territory.holder(sector) == squad.side && supplied[sector.index()]
        });
        let gain = if suppression < rules.calm && !fighting {
            rules.recovery
                * if in_supply {
                    supply.supplied
                } else {
                    supply.cut
                }
        } else {
            0.0
        };
        let squad = squads.get_mut(id).expect("listed above");
        squad.morale = (squad.morale - loss + gain).clamp(0.0, 1.0);
    }
}

mod support;

#[cfg(test)]
mod tests;
