//! `CommanderView`: the world as one side's commander may know it (plan M8, Decision 3).
//!
//! It borrows the stores it reads and exposes only filtered methods; the fields are
//! private, so a doctrine has no way around the fog. It gives the commander its own squads
//! and zones, the enemy soldiers and structures its side sees right now (never a
//! minefield), the territory as the snapshot shows it (holder, capture, contested,
//! supplied, forward: never presence counts), the map's public facts (sectors, borders and
//! which each movement class can cross, rally and staging points, entries, destructibles),
//! the mission's clock (phase, momentum, waves, both homes), and its own side's command
//! points, abilities and assets (plan M9, Decision 10; plan M15, Decision 9: its own guns
//! aren't fog-filtered). Nothing of the enemy's abilities.

use crate::abilities::{Abilities, Asset, assets};
use crate::behavior::SquadState;
use crate::combat::Combat;
use crate::content::{Content, Unit};
use crate::core::clock::Tick;
use crate::core::ids::{
    AbilityDefId, DestructibleId, FrontId, MovementClassId, SectorId, UnitDefId,
};
use crate::core::math::{Bounds, Scalar, Vec2};
use crate::economy::Economy;
use crate::forces::{Forces, PerSide, Rosters, Side, SquadOrder, SquadRef};
use crate::map::{Border, CellArea, DestructibleKind, DestructibleState, Map};
use crate::mission::{Mission, Phase, Waves};
use crate::territory::{self, Territory};
use crate::vision::Vision;
use crate::zones::{self, ZoneRef, Zones};

mod air;
mod knows;

pub use air::{AaKind, Flight, SeenAa, SeenBuilding};
pub use knows::{NextWave, StruckBy};

/// What the commander's view is built from.
pub struct Sources<'a> {
    pub side: Side,
    pub forces: &'a Forces,
    /// Only for its own squads' salvos (`reloaded`): never the enemy's aims.
    pub combat: &'a Combat,
    pub rosters: &'a Rosters,
    pub zones: &'a Zones,
    pub vision: &'a Vision,
    pub territory: &'a Territory,
    pub map: &'a Map,
    pub mission: &'a Mission,
    pub content: &'a Content,
    pub economy: &'a Economy,
    pub abilities: &'a Abilities,
    pub phase: Phase,
    pub waves: Waves,
    pub clock: Tick,
}

pub struct CommanderView<'a> {
    src: Sources<'a>,
    /// Per sector, derived once per view: supplied, and forward (as the snapshot has them).
    supplied: Vec<bool>,
    forward: Vec<bool>,
}

/// One of the commander's own squads with soldiers left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OwnSquad {
    pub squad: SquadRef,
    pub unit: UnitDefId,
    pub centroid: Vec2,
    pub soldiers: u32,
    pub order: SquadOrder,
    pub state: SquadState,
    /// The attack's front it came in on.
    pub front: FrontId,
}

impl OwnSquad {
    /// Falling back or routed: not to be counted on.
    pub fn shaken(&self) -> bool {
        self.state.shaken()
    }
}

/// One of the commander's own abilities.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OwnAbility {
    pub ability: AbilityDefId,
    /// Command points per use.
    pub cost: u32,
    /// How far its target reaches from the aim point, m (an area's radius).
    pub radius: Scalar,
    /// Ready to cast somewhere: off cooldown, or with an asset ready and loaded.
    pub ready: bool,
}

/// One of the commander's own zones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnZone {
    pub zone: ZoneRef,
    pub area: CellArea,
    /// Squads ordered to hold it.
    pub holders: u32,
}

/// An enemy soldier the commander's side sees right now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeenSoldier {
    pub pos: Vec2,
    pub unit: UnitDefId,
}

/// A sector as everyone may know it (the snapshot's sector word).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SectorState {
    pub holder: Side,
    /// 0–1: how far the side that doesn't hold it is to taking it.
    pub capture: Scalar,
    pub contested: bool,
    pub supplied: bool,
    pub forward: bool,
}

impl<'a> CommanderView<'a> {
    pub fn new(src: Sources<'a>) -> CommanderView<'a> {
        let supplied = src.territory.supplied(src.map);
        let forward = territory::forward(src.territory, &supplied, src.content, src.clock);
        CommanderView {
            src,
            supplied,
            forward,
        }
    }

    /// The side it commands.
    pub fn side(&self) -> Side {
        self.src.side
    }

    pub fn clock(&self) -> Tick {
        self.src.clock
    }

    pub fn phase(&self) -> Phase {
        self.src.phase
    }

    /// The attacker's momentum, 0–1.
    pub fn momentum(&self) -> Scalar {
        self.src.territory.momentum()
    }

    pub fn waves(&self) -> Waves {
        self.src.waves
    }

    /// Each side's home.
    pub fn home(&self) -> PerSide<Vec2> {
        self.src.mission.home
    }

    /// A unit's definition (content is public).
    pub fn unit(&self, unit: UnitDefId) -> &Unit {
        self.src.content.unit(unit)
    }

    /// How far a unit's weapon reaches, m.
    pub fn weapon_range(&self, unit: UnitDefId) -> Scalar {
        self.src.content.weapon_of(unit).range
    }

    /// Whether `unit`'s weapon lobs its rounds (a mortar, a rocket truck): it fires from
    /// behind the push, at what the push sees.
    pub fn lobs(&self, unit: UnitDefId) -> bool {
        !self.src.content.weapon_of(unit).trajectory.needs_line()
    }

    /// When the latest reload of one of own `squad`'s salvos started, if one of its
    /// soldiers is reloading now.
    pub fn reloading_since(&self, squad: SquadRef) -> Option<Tick> {
        let id = self.src.forces.squads.find(squad)?;
        if self.src.forces.squads.get(id)?.side != self.src.side {
            return None;
        }
        let roster = self.src.rosters.get(id)?;
        roster
            .members
            .iter()
            .filter_map(|&m| self.src.combat.reloading(m, self.src.clock))
            .map(|(since, _)| since)
            .max()
    }

    /// Whether a unit of `class` can stand at `at`, by the ground as the map has it without
    /// structures (the commander doesn't learn of unseen ones from it).
    pub fn passable(&self, class: MovementClassId, at: Vec2) -> bool {
        let map = self.src.map;
        map.cell_at(at)
            .is_some_and(|c| self.src.content.class(class).passable(map.bare_ground(c)))
    }

    /// Its own squads with soldiers left, in store order.
    pub fn own_squads(&self) -> impl Iterator<Item = OwnSquad> + '_ {
        let side = self.src.side;
        self.src
            .forces
            .squads
            .iter()
            .filter(move |(_, s)| s.side == side)
            .filter_map(|(id, s)| {
                let roster = self.src.rosters.get(id)?;
                Some(OwnSquad {
                    squad: SquadRef::of(id),
                    unit: s.unit,
                    centroid: roster.centroid,
                    soldiers: u32::try_from(roster.members.len()).unwrap_or(u32::MAX),
                    order: s.order,
                    state: s.state,
                    front: s.front,
                })
            })
    }

    /// Where each of its own soldiers stands, in agent store order.
    pub fn own_soldiers(&self) -> impl Iterator<Item = Vec2> + '_ {
        let (side, forces) = (self.src.side, self.src.forces);
        forces.agents.iter().filter_map(move |(_, a)| {
            let squad = forces.squads.get(a.squad)?;
            (squad.side == side).then_some(a.pos)
        })
    }

    /// Its side's command points.
    pub fn command_points(&self) -> u32 {
        self.src.economy.points(self.src.side)
    }

    /// Its side's abilities, in the mission's order.
    pub fn abilities(&self) -> impl Iterator<Item = OwnAbility> + '_ {
        let side = self.src.side;
        self.src
            .mission
            .abilities
            .of(side)
            .uses
            .iter()
            .map(move |&ability| {
                let def = self.src.content.ability(ability);
                let ready = match &def.assets {
                    None => self.src.abilities.ready_in(side, ability, self.src.clock).0 == 0,
                    Some(_) => self
                        .own_assets(ability)
                        .iter()
                        .any(|a| !a.empty() && a.ready_in(self.src.clock).0 == 0),
                };
                OwnAbility {
                    ability,
                    cost: def.cost,
                    radius: def.reach(),
                    ready,
                }
            })
    }

    /// Its side's standing assets for `ability`, in slot order (none for an ability without
    /// assets).
    pub fn own_assets(&self, ability: AbilityDefId) -> Vec<Asset> {
        let Some(def) = &self.src.content.ability(ability).assets else {
            return Vec::new();
        };
        assets::of_side(
            self.src.abilities,
            self.src.map,
            ability,
            def,
            self.src.side,
        )
        .collect()
    }

    /// Whether `ability` can be cast at `at` now: an ability without assets anywhere (its
    /// readiness aside); one with them only if a ready, loaded asset reaches `at`.
    pub fn reaches(&self, ability: AbilityDefId, at: Vec2) -> bool {
        let Some(def) = &self.src.content.ability(ability).assets else {
            return true;
        };
        self.own_assets(ability)
            .iter()
            .any(|a| !a.empty() && a.ready_in(self.src.clock).0 == 0 && def.reaches(a.at, at))
    }

    /// Its own zones, in store order, with how many squads hold each.
    pub fn own_zones(&self) -> impl Iterator<Item = OwnZone> + '_ {
        let side = self.src.side;
        zones::holder_counts(self.src.zones, &self.src.forces.squads)
            .into_iter()
            .filter_map(move |(id, holders)| {
                let z = self.src.zones.get(id)?;
                (z.side == side).then(|| OwnZone {
                    zone: ZoneRef::of(id),
                    area: z.area,
                    holders,
                })
            })
    }

    /// The enemy soldiers its side sees right now, in agent store order.
    pub fn enemies(&self) -> impl Iterator<Item = SeenSoldier> + '_ {
        let (side, forces, vision) = (self.src.side, self.src.forces, self.src.vision);
        forces.agents.iter().filter_map(move |(_, a)| {
            let squad = forces.squads.get(a.squad)?;
            (squad.side != side && vision.sees(side, a.pos)).then_some(SeenSoldier {
                pos: a.pos,
                unit: squad.unit,
            })
        })
    }

    /// The enemy structures with a cell in sight, as their cell areas: never a minefield.
    pub fn enemy_structures(&self) -> impl Iterator<Item = CellArea> + '_ {
        let (side, map, vision) = (self.src.side, self.src.map, self.src.vision);
        map.structures().iter().filter_map(move |(_, s)| {
            let seen = s.side != side
                && self.src.content.structure(s.def).mines().is_none()
                && s.footprint
                    .cells()
                    .into_iter()
                    .any(|c| vision.sees(side, map.cell_center(c)));
            let b = s.footprint.bounds();
            seen.then_some(CellArea {
                x: b.min.x,
                y: b.min.y,
                width: b.max.x - b.min.x + 1,
                height: b.max.y - b.min.y + 1,
            })
        })
    }

    /// How many sectors the map has.
    pub fn sector_count(&self) -> usize {
        self.src.map.sectors.len()
    }

    /// Every sector, in map order.
    pub fn sectors(&self) -> impl Iterator<Item = SectorId> + '_ {
        self.src.map.sectors.iter().map(|(id, _)| id)
    }

    pub fn sector_name(&self, sector: SectorId) -> &str {
        &self.src.map.sectors.get(sector).name
    }

    /// The sector at `pos`.
    pub fn sector_at(&self, pos: Vec2) -> SectorId {
        self.src.map.sectors.sector_at(pos)
    }

    /// A sector as the snapshot shows it.
    pub fn sector(&self, sector: SectorId) -> SectorState {
        let t = self.src.territory;
        let c = t.control(sector);
        SectorState {
            holder: c.holder,
            capture: c.capture,
            contested: t.contested(sector),
            supplied: self.supplied[sector.index()],
            forward: self.forward[sector.index()],
        }
    }

    /// The map's borders, sorted by `(a, b)`.
    pub fn borders(&self) -> &[Border] {
        self.src.map.sectors.borders()
    }

    /// Per border (`borders` order): whether movement class `class` can cross it.
    pub fn crossable(&self, class: MovementClassId) -> &[bool] {
        self.src.territory.crossable_by(class)
    }

    /// Whether some movement class can cross border `i`.
    pub fn crossable_by_any(&self, i: usize) -> bool {
        self.src
            .content
            .classes()
            .any(|(c, _)| self.src.territory.crossable_by(c)[i])
    }

    pub fn rally_point(&self, sector: SectorId) -> Vec2 {
        self.src.map.rally_point(sector)
    }

    /// Where the commander gathers in `sector`: its staging point, or its rally point.
    pub fn staging_point(&self, sector: SectorId) -> Vec2 {
        self.src.map.staging_point(sector)
    }

    /// The map's entries, in file order.
    pub fn entries(&self) -> impl Iterator<Item = Vec2> + '_ {
        self.src.map.entries.iter().map(|e| e.at)
    }

    /// Each bridge and building, and whether it still stands.
    pub fn destructibles(&self) -> impl Iterator<Item = (DestructibleId, DestructibleKind, bool)> {
        self.src
            .map
            .destructibles()
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let id = DestructibleId(u16::try_from(i).expect("at most u16::MAX"));
                (id, d.kind, d.state != DestructibleState::Destroyed)
            })
    }

    pub fn bounds(&self) -> Bounds {
        self.src.map.bounds()
    }

    pub fn cell_size(&self) -> Scalar {
        self.src.map.cell_size()
    }

    /// The map's size in cells.
    pub fn cells(&self) -> (u32, u32) {
        (self.src.map.terrain.width(), self.src.map.terrain.height())
    }
}

#[cfg(test)]
mod tests;
