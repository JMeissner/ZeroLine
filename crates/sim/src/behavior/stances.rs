//! What each soldier is doing within his squad's state: following its movement, standing
//! at a post with cover, or sitting in a building. Written only by `update_agents`.
//!
//! A missing entry means `Free`, so spawning needs no behavior code. Being pinned isn't a
//! stance: it's derived from suppression. Who holds a building, and how full it is, is
//! derived from the stances (`Occupancy`), never stored.

use std::collections::{BTreeMap, BTreeSet};

use slotmap::SecondaryMap;

use crate::behavior::arrival::Arrivals;
use crate::behavior::cadence::Cadence;
use crate::behavior::cover::{self, Search};
use crate::combat::{Aim, Combat};
use crate::content::Content;
use crate::core::grid::{Cell, CellRect};
use crate::core::ids::{AgentId, DestructibleId, SquadId};
use crate::core::math::Vec2;
use crate::forces::{Forces, PerSide, Rosters, Side, Squad, SquadOrder, Squads};
use crate::map::{Map, seats};
use crate::zones::Zones;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Stance {
    /// Follows the squad's movement.
    #[default]
    Free,
    /// Stands at a spot with cover while the squad is stopped, in the cell the cover search
    /// picked (`cover::spot`): its fortification's spot, or where he stood if that's his
    /// own cell, or its center.
    Posted { post: Vec2 },
    /// Sits in a building, at one of its seats (`Map::seats`).
    Seated { building: DestructibleId, seat: u8 },
}

#[derive(Clone, Debug, Default)]
pub struct Stances {
    stances: SecondaryMap<AgentId, Stance>,
}

impl Stances {
    pub fn get(&self, agent: AgentId) -> Stance {
        self.stances.get(agent).copied().unwrap_or_default()
    }

    /// Every stance that isn't `Free`, in agent slot order (for the state hash).
    pub fn iter(&self) -> impl Iterator<Item = (AgentId, Stance)> + '_ {
        self.stances.iter().map(|(id, s)| (id, *s))
    }

    #[cfg(test)]
    pub fn insert_for_test(&mut self, agent: AgentId, stance: Stance) {
        self.set(agent, stance);
    }

    fn set(&mut self, agent: AgentId, stance: Stance) {
        if stance == Stance::Free {
            self.stances.remove(agent);
        } else {
            self.stances.insert(agent, stance);
        }
    }
}

/// Who sits in each building, derived from the stances of the living soldiers. Only the
/// buildings someone sits in have an entry: most of a large map's thousands never do.
pub struct Occupancy<'m> {
    map: &'m Map,
    buildings: BTreeMap<DestructibleId, Held>,
}

#[derive(Clone, Debug)]
struct Held {
    side: Side,
    /// Per seat: taken.
    taken: Vec<bool>,
}

impl<'m> Occupancy<'m> {
    pub fn new(stances: &Stances, squads: &Squads, rosters: &Rosters, map: &'m Map) -> Self {
        let mut occupancy = Occupancy {
            map,
            buildings: BTreeMap::new(),
        };
        for (sid, squad) in squads.iter() {
            let Some(roster) = rosters.get(sid) else {
                continue;
            };
            for &m in roster.members {
                if let Stance::Seated { building, seat } = stances.get(m)
                    && let Some(held) = occupancy.held(building, squad.side)
                {
                    held.side = squad.side;
                    if let Some(t) = held.taken.get_mut(usize::from(seat)) {
                        *t = true;
                    }
                }
            }
        }
        occupancy
    }

    /// The building's entry, made for `side` if no one sits there yet (`None` for a
    /// building the map doesn't have).
    fn held(&mut self, building: DestructibleId, side: Side) -> Option<&mut Held> {
        if building.index() >= self.map.destructibles().len() {
            return None;
        }
        let seats = self.map.seats(building).len();
        Some(self.buildings.entry(building).or_insert_with(|| Held {
            side,
            taken: vec![false; seats],
        }))
    }

    /// The side with soldiers in `building`, if any.
    pub fn holder(&self, building: DestructibleId) -> Option<Side> {
        self.buildings.get(&building).map(|h| h.side)
    }

    /// Seats `side` could still take: none in a building the other side holds.
    #[allow(clippy::cast_possible_truncation)] // capacities are small
    pub fn seats_left(&self, building: DestructibleId, side: Side) -> u32 {
        match self.buildings.get(&building) {
            Some(h) if h.side == side => h.taken.iter().filter(|t| !**t).count() as u32,
            None if building.index() < self.map.destructibles().len() => {
                self.map.seats(building).len() as u32
            }
            // Held by the other side, or not a building of this map.
            _ => 0,
        }
    }

    /// Takes the lowest free seat for `side`, if there is one.
    #[allow(clippy::cast_possible_truncation)] // seats per building fit a u8
    fn take(&mut self, building: DestructibleId, side: Side) -> Option<u8> {
        let held = self.held(building, side)?;
        if held.side != side {
            return None;
        }
        let Some(seat) = held.taken.iter().position(|t| !*t) else {
            if held.taken.is_empty() {
                // A building without seats: no one sits there, so it has no entry.
                self.buildings.remove(&building);
            }
            return None;
        };
        held.taken[seat] = true;
        Some(seat as u8)
    }

    /// The free seats of a building, in seat order.
    #[allow(clippy::cast_possible_truncation)] // seats per building fit a u8
    fn free(&self, building: DestructibleId) -> impl Iterator<Item = u8> + '_ {
        let seats = if building.index() < self.map.destructibles().len() {
            self.map.seats(building).len()
        } else {
            0
        };
        let held = self.buildings.get(&building);
        (0..seats)
            .filter(move |&i| held.is_none_or(|h| !h.taken.get(i).copied().unwrap_or(false)))
            .map(|i| i as u8)
    }

    /// Moves a soldier from one seat to another (free) one of the same building.
    fn swap(&mut self, building: DestructibleId, from: u8, to: u8) {
        if let Some(h) = self.buildings.get_mut(&building) {
            h.taken[usize::from(from)] = false;
            h.taken[usize::from(to)] = true;
        }
    }
}

/// A seated soldier with nothing to shoot at (or aimed at a kind his weapon doesn't prefer
/// while his squad has the kind it does in its sights: `Combat::distracted`), while his
/// squad has an enemy in its sights, moves to the free seat nearest that enemy, if it's
/// nearer than his own.
fn refill_walls(
    stances: &mut Stances,
    occupancy: &mut Occupancy,
    forces: &Forces,
    rosters: &Rosters,
    combat: &Combat,
    map: &Map,
    content: &Content,
) {
    let rules = content.combat();
    for (id, a) in forces.agents.iter() {
        let Stance::Seated { building, seat } = stances.get(id) else {
            continue;
        };
        let idle = match combat.aim(id) {
            Some(Aim::Engaging { target, .. }) => combat.distracted(a, target, forces, content),
            _ => true,
        };
        let enemy = combat
            .candidates(a.squad)
            .first()
            .and_then(|&e| rosters.get(e))
            .map(|r| r.centroid);
        let (Some(enemy), true) = (enemy, idle && !rules.pinned(a.suppression)) else {
            continue;
        };
        let seats = map.seats(building);
        let distance = |s: u8| (map.cell_center(seats[usize::from(s)]) - enemy).length();
        let here = distance(seat) - map.cell_size();
        let nearer = occupancy
            .free(building)
            .map(|s| (distance(s), s))
            .filter(|(d, _)| *d < here)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, to)) = nearer {
            occupancy.swap(building, seat, to);
            stances.set(id, Stance::Seated { building, seat: to });
        }
    }
}

/// The slot and the share of every soldier whose squad holds its zone (and is holding
/// there, not on its way or in contact).
fn zone_slots(
    forces: &Forces,
    zones: &Zones,
    arrivals: &Arrivals,
) -> SecondaryMap<AgentId, (Vec2, CellRect)> {
    let mut out = SecondaryMap::new();
    if zones.is_empty() {
        return out;
    }
    let mut index: SecondaryMap<SquadId, usize> = SecondaryMap::new();
    for (id, a) in forces.agents.iter() {
        // The soldier's index in his squad, in store order.
        let k = index.entry(a.squad).map_or(0, |e| {
            let k = e.or_insert(0);
            *k += 1;
            *k - 1
        });
        let holding = forces.squads.get(a.squad).is_some_and(|s| {
            matches!(s.order, SquadOrder::HoldZone { .. })
                && s.state == crate::behavior::SquadState::Holding
        });
        if holding
            && let Some(share) = arrivals.share(a.squad)
            && let Some(slot) = share.slot(k)
        {
            out.insert(id, (slot, crate::map::cell_rect(share.area)));
        }
    }
    out
}

/// Whether a soldier of `squad` may stay in (or take) a seat in `building`: the squad is
/// garrisoning it, isn't shaken, and it still stands.
fn may_sit(squad: &Squad, building: DestructibleId, map: &Map) -> bool {
    squad.order == SquadOrder::Garrison { building }
        && !squad.state.shaken()
        && map.intact_building(building).is_some()
}

/// One tick of stances, in agent store order (out of contact, only the soldiers whose turn
/// it is: `Cadence`):
/// - Seated soldiers whose squad stopped garrisoning (a new order, or it broke) or whose
///   building fell become `Free`; so do posted soldiers whose squad moves again.
/// - A seated soldier with nothing to shoot at (or distracted from the kind his weapon
///   prefers), while his squad has an enemy in its sights, moves to the free seat nearest
///   that enemy, if it's nearer than his own: a garrison refills the wall it's fighting from.
/// - A soldier of a garrisoning squad standing next to its building takes the lowest free
///   seat.
/// - A free soldier of a stopped squad picks a post with cover (`cover::post`), a cell no
///   one else has, and keeps it until the squad moves again. A soldier of a squad holding
///   its zone looks for it around his slot (his squad's share, `Arrivals::share`), in his share, so the line
///   the player drew is the line that fights, or in a fortification in reach of it; when
///   his slot moves (a squad joined the zone, or left it), he leaves a post that's now out
///   of its reach and picks a new one.
#[allow(clippy::too_many_arguments)] // the stores stances read, spelled out (architecture §3)
pub fn update_agents(
    stances: &mut Stances,
    forces: &Forces,
    rosters: &Rosters,
    combat: &Combat,
    map: &Map,
    content: &Content,
    zones: &Zones,
    arrivals: &Arrivals,
    cadence: &Cadence,
    home: &PerSide<Vec2>,
) {
    stances
        .stances
        .retain(|id, _| forces.agents.get(id).is_some());
    let slots = zone_slots(forces, zones, arrivals);
    for (id, a) in forces.agents.iter() {
        if !cadence.due(id, a.squad) {
            continue;
        }
        let Some(squad) = forces.squads.get(a.squad) else {
            continue;
        };
        let keep = match stances.get(id) {
            Stance::Free => true,
            // A soldier holding a zone keeps his post only while it's in reach of his slot.
            Stance::Posted { post } => {
                let radius = content.unit(squad.unit).cover_search;
                squad.state.stopped()
                    && slots.get(id).is_none_or(|&(at, share)| {
                        map.cell_at(post).is_some_and(|c| {
                            cover::reaches(map, radius, Some(share), at, c).is_some()
                        })
                    })
            }
            Stance::Seated { building, .. } => may_sit(squad, building, map),
        };
        if !keep {
            stances.set(id, Stance::Free);
        }
    }

    let mut occupancy = Occupancy::new(stances, &forces.squads, rosters, map);
    let rules = content.combat();
    refill_walls(
        stances,
        &mut occupancy,
        forces,
        rosters,
        combat,
        map,
        content,
    );
    // One soldier to a cell, whoever's.
    let mut taken: BTreeSet<Cell> = BTreeSet::new();
    for (id, _) in forces.agents.iter() {
        if let Stance::Posted { post } = stances.get(id)
            && let Some(cell) = map.cell_at(post)
        {
            taken.insert(cell);
        }
    }
    for (id, a) in forces.agents.iter() {
        if stances.get(id) != Stance::Free || !cadence.due(id, a.squad) {
            continue;
        }
        let Some(squad) = forces.squads.get(a.squad) else {
            continue;
        };
        let unit = content.unit(squad.unit);
        let class = content.class(unit.movement);
        if let SquadOrder::Garrison { building } = squad.order
            && may_sit(squad, building, map)
            && let Some(cell) = map.cell_at(a.pos)
            && class.passable(map.ground().get(cell).kind())
            && seats::next_to(map.destructible(building).area, cell)
            && let Some(seat) = occupancy.take(building, squad.side)
        {
            stances.set(id, Stance::Seated { building, seat });
            continue;
        }
        if !squad.state.stopped() || unit.cover_search <= 0.0 {
            continue;
        }
        let slot = slots.get(id).copied();
        let search = Search {
            map,
            class,
            rules,
            radius: unit.cover_search,
            per_meter: content.behavior().cover_distance,
            within: slot.map(|(_, share)| share),
        };
        // Holding its zone: around his slot. Otherwise (and in contact on the way): where
        // he stands.
        let around = slot.map_or(a.pos, |(at, _)| at);
        if let Some(cell) = cover::post(&search, around, &taken) {
            taken.insert(cell);
            let post = cover::spot(map, content, cell, around, *home.of(squad.side));
            stances.set(id, Stance::Posted { post });
        }
    }
}

#[cfg(test)]
mod tests;
