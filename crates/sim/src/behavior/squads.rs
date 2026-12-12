//! `update_squads`: the only writer of squad states. Builds each squad's context, runs the
//! state machine (`next_state`), and reports breaking, rallying and taking a building.

use crate::behavior::arrival::{Arrivals, Share};
use crate::behavior::stances::{Occupancy, Stance, Stances};
use crate::behavior::state::{SquadContext, SquadState, next_state};
use crate::combat::{Aim, Combat};
use crate::content::Content;
use crate::core::clock::Tick;
use crate::core::events::{Broke, EventQueue};
use crate::core::ids::SquadId;
use crate::core::math::{Scalar, Vec2};
use crate::forces::{PerSide, Rosters, Side, SquadOrder, SquadRef, Squads};
use crate::map::Map;
use crate::output::PresentationEvent;
use crate::territory::{Rally, Territory, rally_pick};
use crate::zones::{self, Zones};

/// What `update_squads` reads besides the squads.
pub struct Reads<'a> {
    /// This tick's slots and shares, from the states before this update.
    pub arrivals: &'a Arrivals,
    pub rosters: &'a Rosters,
    pub combat: &'a Combat,
    pub stances: &'a Stances,
    pub map: &'a Map,
    pub content: &'a Content,
    pub home: &'a PerSide<Vec2>,
    pub zones: &'a Zones,
    /// Last tick's territory: where shaken squads may run.
    pub territory: &'a Territory,
    pub clock: Tick,
}

/// Moves every squad with soldiers to its next state; a squad that starts falling back or
/// breaks picks where it runs (`territory::rally_pick`). A squad that breaks pushes `Broke`
/// (for the morale cascade) and `SquadBroke`; one that stops falling back or running pushes
/// `SquadRallied`; one that settles into its building pushes `Garrisoned`.
#[allow(clippy::too_many_lines)] // one pass over the squads: each transition and its events
pub fn update_squads(
    squads: &mut Squads,
    r: &Reads<'_>,
    broke: &mut EventQueue<Broke>,
    out: &mut EventQueue<PresentationEvent>,
) {
    let occupancy = Occupancy::new(r.stances, squads, r.rosters, r.map);
    let arrivals = r.arrivals;
    let rules = r.content.behavior();
    let ids: Vec<SquadId> = squads.iter().map(|(id, _)| id).collect();
    for id in ids {
        let squad = *squads.get(id).expect("listed above");
        let Some(roster) = r.rosters.get(id) else {
            continue;
        };
        // Arrived when its centroid is inside its slot (or its share of the zone). Once
        // holding, a looser reach: its soldiers have spread to their posts, and it shouldn't
        // start walking again.
        let holding = squad.state == SquadState::Holding;
        let slack = r.content.spacing_of(squad.unit) + r.content.unit(squad.unit).cover_search;
        let arrived = match (squad.order, arrivals.slot(id), arrivals.share(id)) {
            // On its point, as near as its own body: whatever its state, it's planted.
            (SquadOrder::Emplaced { at, .. }, _, _) => {
                (roster.centroid - at).length() <= r.content.unit(squad.unit).radius
            }
            _ if squad.state.shaken() => false,
            (SquadOrder::HoldZone { .. }, _, Some(share)) => {
                let margin = if holding {
                    slack
                } else {
                    r.content.spacing_of(squad.unit)
                };
                in_share(share, roster.centroid, margin, r.map.cell_size())
            }
            // Engineers with nothing left to build hold where they stand.
            (SquadOrder::Construct { .. }, None, _) => true,
            (order, Some(slot), _) if order.to().is_some() => {
                let reach = if holding {
                    slot.radius + slack
                } else {
                    slot.radius
                };
                (roster.centroid - slot.point).length() <= reach
            }
            _ => false,
        };
        let seated = roster
            .members
            .iter()
            .filter(|&&m| matches!(r.stances.get(m), Stance::Seated { .. }))
            .count();
        let seats_left = match squad.order {
            SquadOrder::Garrison { building } if r.map.intact_building(building).is_some() => {
                occupancy.seats_left(building, squad.side)
            }
            _ => 0,
        };
        let context = SquadContext {
            order: squad.order,
            morale: squad.morale,
            now: r.clock,
            arrived,
            engaged: roster
                .members
                .iter()
                .any(|&m| matches!(r.combat.aim(m), Some(Aim::Engaging { .. }))),
            suppression: roster.suppression,
            soldiers: u32::try_from(roster.members.len()).expect("squads are small"),
            seated: u32::try_from(seated).expect("squads are small"),
            seats_left,
            rally: rally_pick(r.territory, r.map, squad.side, roster.centroid),
            kept: kept(squad.state, squad.side, r.territory),
        };
        let next = next_state(squad.state, &context, rules);
        let (squad_ref, side) = (SquadRef::of(id), squad.side);
        if next.routed() && !squad.state.routed() {
            broke.push(Broke {
                squad: id,
                side,
                at: roster.centroid,
            });
            out.push(PresentationEvent::SquadBroke {
                squad: squad_ref,
                side,
                unit: squad.unit.0,
                at: roster.centroid,
            });
        }
        if squad.state.shaken() && !next.shaken() {
            out.push(PresentationEvent::SquadRallied {
                squad: squad_ref,
                side,
            });
        }
        if let SquadOrder::Garrison { building } = squad.order
            && next == SquadState::Holding
            && squad.state != SquadState::Holding
            && seated > 0
        {
            out.push(PresentationEvent::Garrisoned {
                squad: squad_ref,
                side,
                building,
            });
        }
        squads.get_mut(id).expect("listed above").state = next;
    }
}

/// Whether `side` still holds the sector a shaken squad runs to (true for home, and for a
/// squad that isn't shaken).
fn kept(state: SquadState, side: Side, territory: &Territory) -> bool {
    match state.rally() {
        Some(Rally::Sector(s)) => territory.holder(s) == side,
        Some(Rally::Home) | None => true,
    }
}

/// Whether `p` is inside the share's area grown by `margin` m.
fn in_share(share: &Share, p: Vec2, margin: Scalar, cell_size: Scalar) -> bool {
    let (min, max) = zones::bounds(share.area, cell_size);
    p.x >= min.x - margin && p.x <= max.x + margin && p.y >= min.y - margin && p.y <= max.y + margin
}
