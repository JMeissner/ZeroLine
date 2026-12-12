//! What the commander knows of the air war (plan M23), fog-fair: the anti-air and the
//! buildings worth a strike that its side sees right now, and the way its own aircraft would
//! fly. What a weapon reaches and how far a radar looks are public, like all content.

use crate::abilities::{Asset, assets, largest, line_end};
use crate::ai::view::{CommanderView, OwnAbility};
use crate::air::path::plane_path;
use crate::content::{AirFire, Aircraft, AirframeDef, ApproachDef, StructureEffect, TargetDef};
use crate::core::clock::Duration;
use crate::core::ids::{AbilityDefId, AircraftDefId, SquadId, StructureDefId, UnitDefId};
use crate::core::math::{Scalar, Vec2};
use crate::orders::Target;

/// A weapon is anti-air when it reaches this high, m: the AA units' reach 1,500 m and more,
/// a machine gun's, an autocannon's or a tank gun's at most 400 m.
const AA_CEILING: Scalar = 1000.0;

/// Enemy anti-air its side sees: one squad's soldiers (or its gun, or vehicle) in sight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeenAa {
    pub unit: UnitDefId,
    /// Their middle.
    pub at: Vec2,
    /// How many of them fire.
    pub shooters: u16,
}

/// An enemy building its side sees that's worth a strike: one abilities are cast from, or a
/// radar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeenBuilding {
    pub def: StructureDefId,
    pub at: Vec2,
}

/// How an anti-air unit fires at aircraft, and how often.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AaKind {
    pub fire: AirFire,
    /// s between shots.
    pub interval: Scalar,
}

/// The way one of its own abilities would fly (the aircraft of `air::flight`, without the
/// timing): what its anti-air risk is weighed along.
#[derive(Clone, Debug, PartialEq)]
pub struct Flight {
    pub aircraft: AircraftDefId,
    /// How many fly together.
    pub count: u8,
    /// Its way, m.
    pub path: Vec<Vec2>,
    /// Where it stays, and for how long, s (a gunship, a drone, a fighter).
    pub stay: Option<(Vec2, Scalar)>,
}

impl CommanderView<'_> {
    /// Whether `unit` is anti-air: its weapon reaches a jet.
    pub fn anti_air(&self, unit: UnitDefId) -> bool {
        self.aa_kind(unit).is_some()
    }

    /// How `unit` fires at aircraft, if it's anti-air.
    pub fn aa_kind(&self, unit: UnitDefId) -> Option<AaKind> {
        let weapon = self.src.content.weapon_of(unit);
        let fire = *weapon.targets.air()?;
        (fire.ceiling >= AA_CEILING).then(|| AaKind {
            fire,
            interval: weapon.interval.seconds().max(0.05),
        })
    }

    /// Whether `unit`'s bodies are vehicles or guns, not soldiers.
    pub fn vehicle(&self, unit: UnitDefId) -> bool {
        largest::vehicle(self.unit(unit))
    }

    /// Its ability `ability`, if it can be cast somewhere now: the mission gives it to the
    /// side, it's ready, its side can pay, and a plane has an air entry to come from.
    pub fn castable(&self, ability: AbilityDefId) -> Option<OwnAbility> {
        self.abilities().find(|a| {
            a.ability == ability
                && a.ready
                && self.command_points() >= a.cost
                && self.can_fly(ability)
        })
    }

    /// Whether a structure stands at `at`, as far as it knows: one of its own side's, or one
    /// of the enemy's in sight (never a minefield).
    pub fn built_on(&self, at: Vec2) -> bool {
        let (map, side) = (self.src.map, self.src.side);
        map.cell_at(at).is_some_and(|cell| {
            map.structures()
                .iter()
                .filter(|(_, s)| s.side == side || self.sees(at))
                .filter(|(_, s)| self.src.content.structure(s.def).mines().is_none())
                .any(|(_, s)| s.footprint.cells().contains(&cell))
        })
    }

    /// Whether one of its own soldiers stands within `r` m of `at`.
    pub fn own_within(&self, at: Vec2, r: Scalar) -> bool {
        self.own_soldiers()
            .any(|p| (p - at).length_squared() <= r * r)
    }

    /// Whether its side sees the spot `at` right now.
    pub fn sees(&self, at: Vec2) -> bool {
        self.src.vision.sees(self.src.side, at)
    }

    /// The enemy anti-air in sight, squad by squad, in agent store order.
    #[allow(clippy::cast_precision_loss)] // a squad's soldiers
    pub fn enemy_aa(&self) -> Vec<SeenAa> {
        let (side, forces) = (self.src.side, self.src.forces);
        let mut seen: Vec<(SquadId, UnitDefId, Vec2, u16)> = Vec::new();
        for (_, a) in forces.agents.iter() {
            let Some(squad) = forces.squads.get(a.squad) else {
                continue;
            };
            if squad.side == side || !self.anti_air(squad.unit) || !self.sees(a.pos) {
                continue;
            }
            match seen.iter_mut().find(|(id, ..)| *id == a.squad) {
                Some((_, _, sum, n)) => {
                    *sum += a.pos;
                    *n += 1;
                }
                None => seen.push((a.squad, squad.unit, a.pos, 1)),
            }
        }
        seen.into_iter()
            .map(|(_, unit, sum, shooters)| SeenAa {
                unit,
                at: sum / Scalar::from(shooters),
                shooters,
            })
            .collect()
    }

    /// The enemy's finished buildings with a cell in sight that are worth a strike: those
    /// any ability is cast from, and radars.
    pub fn enemy_buildings(&self) -> Vec<SeenBuilding> {
        let map = self.src.map;
        map.structures()
            .iter()
            .filter(|(_, s)| s.side != self.src.side && s.standing() && self.worth_a_strike(s.def))
            .filter(|(_, s)| {
                let cells = s.footprint.cells();
                cells.into_iter().any(|c| self.sees(map.cell_center(c)))
            })
            .map(|(_, s)| SeenBuilding {
                def: s.def,
                at: map.footprint_center(&s.footprint),
            })
            .collect()
    }

    fn worth_a_strike(&self, def: StructureDefId) -> bool {
        self.radar(def).is_some()
            || self
                .src
                .content
                .abilities()
                .any(|(_, a)| a.assets.as_ref().is_some_and(|s| s.of_kind(def)))
    }

    /// How far a building of kind `def` tracks aircraft, m, if it's a radar.
    pub fn radar(&self, def: StructureDefId) -> Option<Scalar> {
        self.src.content.structure(def).radar
    }

    /// What a building of kind `def` withstands.
    pub fn hp(&self, def: StructureDefId) -> Scalar {
        match self.src.content.structure(def).effect {
            StructureEffect::Ground { hp, .. } => hp,
            StructureEffect::Mines(_) => 0.0,
        }
    }

    pub fn aircraft(&self, def: AircraftDefId) -> &Aircraft {
        self.src.content.aircraft(def)
    }

    /// What `ability`'s impacts do to a building together.
    pub fn structure_damage(&self, ability: AbilityDefId) -> Scalar {
        let timeline = &self.src.content.ability(ability).timeline;
        timeline
            .iter()
            .filter_map(|b| match b.action {
                crate::content::Action::Impact {
                    structure_damage, ..
                } => Some(structure_damage),
                _ => None,
            })
            .sum()
    }

    /// The way `ability` would fly to `target` if it were cast now; `None` for one nothing
    /// flies (shells), or that has nowhere to come from.
    pub fn flight(&self, ability: AbilityDefId, target: Target) -> Option<Flight> {
        let def = self.src.content.ability(ability);
        let carrier = def.carrier?;
        let aircraft = self.src.content.aircraft(carrier.aircraft);
        let (from, to) = match (target, def.target) {
            (Target::Point { at }, _) => (at, at),
            (Target::Line { from, toward }, TargetDef::Line { length, .. }) => {
                (from, line_end(from, toward, length))
            }
            (Target::Line { .. } | Target::Lift { .. }, _) => return None,
        };
        let plane = matches!(def.approach, ApproachDef::AirEntry { .. });
        let home = if plane {
            let (side, map) = (self.src.side, self.src.map);
            self.src.mission.air_entry(side, from, map)?
        } else {
            self.next_asset(ability, from)?.at
        };
        let stay = def.station().map(|s| (from, s.lasts.seconds()));
        // A missile and a loitering munition are spent at the target.
        let spent = aircraft.airframe == AirframeDef::Missile || def.loiter().is_some();
        let path = if spent {
            vec![home, from]
        } else if plane && stay.is_none() {
            let line_up = aircraft.speed * def.warning().seconds();
            let mut path = plane_path(home, from, to, line_up);
            path.extend(self.way_out(&path));
            path
        } else {
            vec![home, from, home]
        };
        Some(Flight {
            aircraft: carrier.aircraft,
            count: carrier.count.max(1),
            path,
            stay,
        })
    }

    /// Straight on from `path`'s end until it's past the map's edge.
    fn way_out(&self, path: &[Vec2]) -> Option<Vec2> {
        let [.., before, last] = *path else {
            return None;
        };
        let b = self.bounds();
        Some(last + (last - before).normalize_or_zero() * (b.width + b.height))
    }

    /// The asset a cast of `ability` at `at` would take now.
    fn next_asset(&self, ability: AbilityDefId, at: Vec2) -> Option<Asset> {
        let def = self.src.content.ability(ability).assets.as_ref()?;
        let standing = self.own_assets(ability);
        assets::pick(&standing, def, at, &[], Duration(0), self.src.clock).ok()
    }
}
