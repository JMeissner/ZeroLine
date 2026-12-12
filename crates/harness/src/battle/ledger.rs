//! `--ledger`: why a battle went the way it did. One line per unit type and side (squads,
//! soldiers, lost, broke, kills, kills per 100 of its cost, shots, hits, squads bought in the
//! assault, the Supplies its kills earned), one per ability
//! (casts, kills, soldiers pinned by its impacts), one per structure (built, lost, and for
//! an ability's asset the shots it fired and how many ran out of ammo; mine kills), one per
//! aircraft kind (sorties, shot down, soldiers its crashes and its own fire killed) and one per unit that fired
//! at aircraft (shots, hits, aircraft it shot down), summed over every seed.
//!
//! A kill is credited by its `Killed { by }`: a shot to the unit of the killer's side that
//! carries the weapon (each unit has its own weapon in the shipped content; with a shared
//! weapon, the first such unit), a blast to the ability that made it, the minefields, or
//! the bridges blown.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use sim::core::events::{Blast, Cause};
use sim::forces::{Side, SquadRef};
use sim::{PresentationEvent, Sim};

/// One unit type on one side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UnitLine {
    pub squads: u32,
    pub soldiers: u32,
    pub lost: u32,
    pub broke: u32,
    pub kills: u32,
    /// The kills that were armored soldiers.
    pub armor: u32,
    pub shots: u32,
    pub hits: u32,
    /// Shots at aircraft, those that hit, and the aircraft it shot down (plan M18).
    pub air_shots: u32,
    pub air_hits: u32,
    pub downed: u32,
    /// Squads bought during the assault (in `squads` too), and the Supplies its kills earned.
    pub bought: u32,
    pub bounty: f32,
}

/// One aircraft kind on one side (plan M18).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AircraftLine {
    pub sorties: u32,
    pub downed: u32,
    /// Soldiers (of either side) killed where its downed ones crashed.
    pub crash_kills: u32,
    /// An armed kind's shots at aircraft, those that hit, and the aircraft it shot down
    /// (plan M21: fighters).
    pub air_shots: u32,
    pub air_hits: u32,
    pub kills: u32,
    /// Soldiers its own fire killed on the ground (plan M22: gunships).
    pub ground_kills: u32,
}

/// One ability on one side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AbilityLine {
    pub casts: u32,
    pub kills: u32,
    /// Soldiers pinned right after one of its impacts, within its radius (counted per
    /// impact).
    pub pinned: u32,
}

/// One structure type on one side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StructureLine {
    pub built: u32,
    /// Destroyed by the end of the battle.
    pub lost: u32,
    /// Casts its assets fired (counted for those still standing at the end), and how many
    /// were empty then.
    pub fired: u32,
    pub empty: u32,
    /// Soldiers its mines killed (a minefield's).
    pub kills: u32,
}

/// The tallies of one battle, or of many added up. Indexed `[side][catalog index]`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ledger {
    pub units: [Vec<UnitLine>; 2],
    pub abilities: [Vec<AbilityLine>; 2],
    pub structures: [Vec<StructureLine>; 2],
    pub aircraft: [Vec<AircraftLine>; 2],
    /// Soldiers killed by bridges blown, per side of the dead.
    pub demolition_kills: [u32; 2],
    /// Squads already counted.
    seen: BTreeSet<(u32, u32)>,
    /// The structures standing when the assault started: ref, side, def.
    standing: Vec<(sim::map::StructureRef, Side, u16)>,
}

fn grow<T: Default + Clone>(v: &mut Vec<T>, i: usize) -> &mut T {
    if v.len() <= i {
        v.resize(i + 1, T::default());
    }
    &mut v[i]
}

fn other(side: Side) -> Side {
    match side {
        Side::Defender => Side::Attacker,
        Side::Attacker => Side::Defender,
    }
}

impl Ledger {
    fn unit(&mut self, side: Side, unit: u16) -> &mut UnitLine {
        grow(&mut self.units[side as usize], usize::from(unit))
    }

    fn ability(&mut self, side: Side, ability: u16) -> &mut AbilityLine {
        grow(&mut self.abilities[side as usize], usize::from(ability))
    }

    fn aircraft(&mut self, side: Side, aircraft: u16) -> &mut AircraftLine {
        grow(&mut self.aircraft[side as usize], usize::from(aircraft))
    }

    /// The aircraft kind armed with `weapon` (plan M21), if one is.
    fn flyer(sim: &Sim, weapon: u16) -> Option<u16> {
        sim.content()
            .aircraft_kinds()
            .find(|(_, k)| k.weapon.is_some_and(|w| w.0 == weapon))
            .map(|(id, _)| id.0)
    }

    /// The unit that fires `weapon`.
    fn shooter(sim: &Sim, weapon: u16) -> Option<u16> {
        sim.content()
            .units()
            .find(|(_, u)| u.weapon.0 == weapon)
            .map(|(id, _)| id.0)
    }

    /// Counts the squads not seen before, with the soldiers they have now. Called when the
    /// assault starts and after every tick a wave arrives (and once a second, for squads
    /// bought in the assault).
    pub fn muster(&mut self, sim: &Sim) {
        let forces = sim.forces();
        for (id, squad) in forces.squads.iter() {
            let r = SquadRef::of(id);
            if !self.seen.insert((r.index, r.version)) {
                continue;
            }
            let soldiers = u32::try_from(forces.agents.of_squad(id).count()).unwrap_or(0);
            let line = self.unit(squad.side, squad.unit.0);
            line.squads += 1;
            line.soldiers += soldiers;
        }
    }

    /// The structures standing when the assault starts.
    pub fn built(&mut self, sim: &Sim) {
        for (id, s) in sim.map().structures().iter() {
            grow(&mut self.structures[s.side as usize], usize::from(s.def.0)).built += 1;
            self.standing
                .push((sim::map::StructureRef::of(id), s.side, s.def.0));
        }
    }

    /// At the battle's end: which of the structures standing at the start are gone, and what
    /// the assets still standing fired and whether they're empty.
    pub fn finish(&mut self, sim: &Sim) {
        let content = sim.content();
        for &(r, side, def) in &self.standing {
            let line = grow(&mut self.structures[side as usize], usize::from(def));
            let Some(id) = sim.map().structures().find(r) else {
                line.lost += 1;
                continue;
            };
            // Each ability cast from it reloads and counts its shots apart (plan M20): it
            // fired them all, and it's empty when every one is.
            let kind = sim::core::ids::StructureDefId(def);
            let casts_from = content.abilities().filter_map(|(a, d)| {
                let assets = d.assets.as_ref().filter(|s| s.of_kind(kind))?;
                Some((sim.asset_use(id, a), assets))
            });
            let mut any = false;
            let mut empty = true;
            for (used, assets) in casts_from {
                any = true;
                line.fired += used.fired;
                empty &= assets.ammo_left(used.fired) == 0;
            }
            if any && empty {
                line.empty += 1;
            }
        }
    }

    /// Reads one tick's events (after the step that made them).
    pub fn record(&mut self, sim: &Sim, events: &[PresentationEvent]) {
        for e in events {
            match *e {
                PresentationEvent::Killed { unit, side, by, .. } => {
                    self.unit(side, unit).lost += 1;
                    match by {
                        Cause::Weapon { weapon } => {
                            self.credit(sim, other(side), weapon, unit);
                            self.pay(sim, other(side), weapon, unit);
                        }
                        Cause::Blast {
                            from: Blast::Ability { ability, side: by },
                        } => self.ability(by, ability).kills += 1,
                        // A side's soldiers never set off its own mines: the field is the
                        // other side's.
                        Cause::Blast {
                            from: Blast::Mine { structure },
                        } => {
                            grow(
                                &mut self.structures[other(side) as usize],
                                usize::from(structure),
                            )
                            .kills += 1;
                        }
                        Cause::Blast {
                            from: Blast::Weapon { weapon, side: by },
                            // Credited like an ability's: friends it hit count too, but earn
                            // nothing.
                        } => {
                            self.credit(sim, by, weapon, unit);
                            if by != side {
                                self.pay(sim, by, weapon, unit);
                            }
                        }
                        Cause::Blast {
                            from: Blast::Demolition,
                        } => self.demolition_kills[side as usize] += 1,
                        Cause::Blast {
                            from: Blast::Crash { aircraft, side: by },
                        } => self.aircraft(by, aircraft).crash_kills += 1,
                    }
                }
                PresentationEvent::Shot {
                    weapon, side, hit, ..
                } => {
                    if let Some(u) = Self::shooter(sim, weapon) {
                        let line = self.unit(side, u);
                        line.shots += 1;
                        line.hits += u32::from(hit);
                    }
                }
                PresentationEvent::SquadBroke { side, unit, .. } => {
                    self.unit(side, unit).broke += 1;
                }
                PresentationEvent::StrikeCalled { side, ability, .. } => {
                    self.ability(side, ability).casts += 1;
                    self.air(sim, e);
                }
                PresentationEvent::AirShot { .. } | PresentationEvent::AircraftDowned { .. } => {
                    self.air(sim, e);
                }
                PresentationEvent::Explosion {
                    at,
                    radius,
                    from: Blast::Ability { ability, side },
                } => {
                    let rules = sim.content().combat();
                    let pinned = sim
                        .forces()
                        .agents
                        .iter()
                        .filter(|(_, a)| {
                            (a.pos - at).length() <= radius && rules.pinned(a.suppression)
                        })
                        .count();
                    self.ability(side, ability).pinned += u32::try_from(pinned).unwrap_or(0);
                }
                PresentationEvent::SquadRecruited { side, unit, .. } => {
                    self.unit(side, unit).bought += 1;
                    self.muster(sim);
                }
                PresentationEvent::WaveArrived { .. } => self.muster(sim),
                _ => {}
            }
        }
    }

    /// A soldier of `unit` killed by `by`'s `weapon`: its unit's kill, or its aircraft's.
    fn credit(&mut self, sim: &Sim, by: Side, weapon: u16, unit: u16) {
        if let Some(u) = Self::shooter(sim, weapon) {
            let armored = sim
                .content()
                .unit(sim::core::ids::UnitDefId(unit))
                .armored();
            let line = self.unit(by, u);
            line.kills += 1;
            line.armor += u32::from(armored);
        } else if let Some(k) = Self::flyer(sim, weapon) {
            self.aircraft(by, k).ground_kills += 1;
        }
    }

    /// The bounty for a soldier of `unit`, to the unit of `by`'s that fires `weapon`.
    fn pay(&mut self, sim: &Sim, by: Side, weapon: u16, unit: u16) {
        if let Some(u) = Self::shooter(sim, weapon) {
            let unit = sim::core::ids::UnitDefId(unit);
            let bounty = sim::supplies::bounty(unit, sim.content(), sim.mission());
            self.unit(by, u).bounty += bounty;
        }
    }

    /// An event of the air (plan M18): a strike's sorties, a shot at an aircraft, an aircraft
    /// shot down.
    fn air(&mut self, sim: &Sim, e: &PresentationEvent) {
        match *e {
            PresentationEvent::StrikeCalled { side, ability, .. } => {
                let def = sim.content().ability(sim::core::ids::AbilityDefId(ability));
                if let Some(c) = def.carrier {
                    self.aircraft(side, c.aircraft.0).sorties += u32::from(c.count);
                }
            }
            PresentationEvent::AirShot {
                weapon, side, hit, ..
            } => {
                if let Some(u) = Self::shooter(sim, weapon) {
                    let line = self.unit(side, u);
                    line.air_shots += 1;
                    line.air_hits += u32::from(hit);
                } else if let Some(k) = Self::flyer(sim, weapon) {
                    let line = self.aircraft(side, k);
                    line.air_shots += 1;
                    line.air_hits += u32::from(hit);
                }
            }
            PresentationEvent::AircraftDowned {
                aircraft,
                side,
                by,
                weapon,
                ..
            } => {
                self.aircraft(side, aircraft).downed += 1;
                if let Some(u) = Self::shooter(sim, weapon) {
                    self.unit(by, u).downed += 1;
                } else if let Some(k) = Self::flyer(sim, weapon) {
                    self.aircraft(by, k).kills += 1;
                }
            }
            _ => {}
        }
    }

    /// Adds another battle's tallies.
    pub fn add(&mut self, other: &Ledger) {
        for side in 0..2 {
            for (i, l) in other.units[side].iter().enumerate() {
                let mine = grow(&mut self.units[side], i);
                mine.squads += l.squads;
                mine.soldiers += l.soldiers;
                mine.lost += l.lost;
                mine.broke += l.broke;
                mine.kills += l.kills;
                mine.armor += l.armor;
                mine.shots += l.shots;
                mine.hits += l.hits;
                mine.air_shots += l.air_shots;
                mine.air_hits += l.air_hits;
                mine.downed += l.downed;
                mine.bought += l.bought;
                mine.bounty += l.bounty;
            }
            for (i, l) in other.aircraft[side].iter().enumerate() {
                let mine = grow(&mut self.aircraft[side], i);
                mine.sorties += l.sorties;
                mine.downed += l.downed;
                mine.crash_kills += l.crash_kills;
                mine.air_shots += l.air_shots;
                mine.air_hits += l.air_hits;
                mine.kills += l.kills;
                mine.ground_kills += l.ground_kills;
            }
            for (i, l) in other.abilities[side].iter().enumerate() {
                let mine = grow(&mut self.abilities[side], i);
                mine.casts += l.casts;
                mine.kills += l.kills;
                mine.pinned += l.pinned;
            }
            for (i, l) in other.structures[side].iter().enumerate() {
                let mine = grow(&mut self.structures[side], i);
                mine.built += l.built;
                mine.lost += l.lost;
                mine.fired += l.fired;
                mine.empty += l.empty;
                mine.kills += l.kills;
            }
            self.demolition_kills[side] += other.demolition_kills[side];
        }
    }

    /// The unit's line, by id, on `side` (for `sweep --watch`).
    pub fn unit_line(
        &self,
        content: &sim::content::Content,
        side: Side,
        id: &str,
    ) -> Option<UnitLine> {
        let (unit, _) = content.units().find(|(_, u)| u.id == id)?;
        self.units[side as usize].get(usize::from(unit.0)).copied()
    }
}

/// `kills/100` (of its cost) for the defender (what a squad bought), `—` for the attacker.
#[allow(clippy::cast_precision_loss)]
pub fn per_cost(side: Side, line: &UnitLine, cost: u32) -> String {
    let paid = line.squads * cost;
    if side == Side::Attacker || paid == 0 {
        "—".into()
    } else {
        format!("{:.1}", f64::from(line.kills) * 100.0 / f64::from(paid))
    }
}

/// `4 (9%)`.
pub fn hits(line: &UnitLine) -> String {
    if line.shots == 0 {
        return "0".into();
    }
    format!(
        "{} ({:.0}%)",
        line.hits,
        f64::from(line.hits) * 100.0 / f64::from(line.shots)
    )
}

fn side_letter(side: Side) -> &'static str {
    match side {
        Side::Defender => "D",
        Side::Attacker => "A",
    }
}

/// The ledger as a table.
pub fn table(content: &sim::content::Content, ledger: &Ledger) -> String {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "{:<14} {:<4} {:>6} {:>8} {:>5} {:>5} {:>5} {:>5} {:>9} {:>7} {:>12} {:>6} {:>6}",
        "unit",
        "side",
        "squads",
        "soldiers",
        "lost",
        "broke",
        "kills",
        "armor",
        "kills/100",
        "shots",
        "hits",
        "bought",
        "bounty"
    );
    for side in [Side::Defender, Side::Attacker] {
        for (i, l) in ledger.units[side as usize].iter().enumerate() {
            if l.squads == 0 && l.lost == 0 {
                continue;
            }
            let unit = content.unit(sim::core::ids::UnitDefId(u16::try_from(i).unwrap_or(0)));
            let _ = writeln!(
                s,
                "{:<14} {:<4} {:>6} {:>8} {:>5} {:>5} {:>5} {:>5} {:>9} {:>7} {:>12} {:>6} {:>6.0}",
                unit.name,
                side_letter(side),
                l.squads,
                l.soldiers,
                l.lost,
                l.broke,
                l.kills,
                l.armor,
                per_cost(side, l, unit.cost),
                l.shots,
                hits(l),
                l.bought,
                l.bounty,
            );
        }
    }
    let _ = writeln!(
        s,
        "{:<20} {:<4} {:>6} {:>6} {:>7}",
        "ability", "side", "casts", "kills", "pinned"
    );
    for side in [Side::Defender, Side::Attacker] {
        for (i, l) in ledger.abilities[side as usize].iter().enumerate() {
            if l.casts == 0 {
                continue;
            }
            let ability =
                content.ability(sim::core::ids::AbilityDefId(u16::try_from(i).unwrap_or(0)));
            let _ = writeln!(
                s,
                "{:<20} {:<4} {:>6} {:>6} {:>7}",
                ability.name,
                side_letter(side),
                l.casts,
                l.kills,
                l.pinned
            );
        }
    }
    structure_rows(&mut s, content, ledger);
    air_rows(&mut s, content, ledger);
    let _ = write!(
        s,
        "bridges blown: killed D {} · A {}",
        ledger.demolition_kills[0], ledger.demolition_kills[1]
    );
    s
}

/// The aircraft rows (sorties, shot down, crash and ground kills) and the AA rows (air shots, hits,
/// aircraft shot down, by unit and then by armed aircraft), only for what flew or fired.
fn air_rows(s: &mut String, content: &sim::content::Content, ledger: &Ledger) {
    let flew = ledger.aircraft.iter().flatten().any(|l| l.sorties > 0);
    let fired = ledger.units.iter().flatten().any(|l| l.air_shots > 0);
    if !flew && !fired {
        return;
    }
    let _ = writeln!(
        *s,
        "{:<20} {:<4} {:>7} {:>6} {:>12} {:>13}",
        "aircraft", "side", "sorties", "downed", "crash kills", "ground kills"
    );
    for side in [Side::Defender, Side::Attacker] {
        for (i, l) in ledger.aircraft[side as usize].iter().enumerate() {
            if l.sorties == 0 {
                continue;
            }
            let kind =
                content.aircraft(sim::core::ids::AircraftDefId(u16::try_from(i).unwrap_or(0)));
            let _ = writeln!(
                *s,
                "{:<20} {:<4} {:>7} {:>6} {:>12} {:>13}",
                kind.name,
                side_letter(side),
                l.sorties,
                l.downed,
                l.crash_kills,
                l.ground_kills
            );
        }
    }
    let _ = writeln!(
        *s,
        "{:<20} {:<4} {:>9} {:>12} {:>6}",
        "anti-air", "side", "air shots", "hits", "downed"
    );
    for side in [Side::Defender, Side::Attacker] {
        for (i, l) in ledger.units[side as usize].iter().enumerate() {
            if l.air_shots == 0 {
                continue;
            }
            let unit = content.unit(sim::core::ids::UnitDefId(u16::try_from(i).unwrap_or(0)));
            let hit = UnitLine {
                shots: l.air_shots,
                hits: l.air_hits,
                ..UnitLine::default()
            };
            let _ = writeln!(
                *s,
                "{:<20} {:<4} {:>9} {:>12} {:>6}",
                unit.name,
                side_letter(side),
                l.air_shots,
                hits(&hit),
                l.downed
            );
        }
    }
    for side in [Side::Defender, Side::Attacker] {
        for (i, l) in ledger.aircraft[side as usize].iter().enumerate() {
            if l.air_shots == 0 {
                continue;
            }
            let kind =
                content.aircraft(sim::core::ids::AircraftDefId(u16::try_from(i).unwrap_or(0)));
            let hit = UnitLine {
                shots: l.air_shots,
                hits: l.air_hits,
                ..UnitLine::default()
            };
            let _ = writeln!(
                *s,
                "{:<20} {:<4} {:>9} {:>12} {:>6}",
                kind.name,
                side_letter(side),
                l.air_shots,
                hits(&hit),
                l.kills
            );
        }
    }
}

/// The structure rows: built, lost, and for an ability's asset what it fired and how many
/// ran out; a minefield's kills.
fn structure_rows(s: &mut String, content: &sim::content::Content, ledger: &Ledger) {
    let _ = writeln!(
        *s,
        "{:<20} {:<4} {:>6} {:>5} {:>6} {:>6} {:>6}",
        "structure", "side", "built", "lost", "fired", "empty", "kills"
    );
    for side in [Side::Defender, Side::Attacker] {
        for (i, l) in ledger.structures[side as usize].iter().enumerate() {
            if l.built == 0 {
                continue;
            }
            let kind = content.structure(sim::core::ids::StructureDefId(
                u16::try_from(i).unwrap_or(0),
            ));
            let kills = if kind.mines().is_some() {
                l.kills.to_string()
            } else {
                "—".into()
            };
            let id = sim::core::ids::StructureDefId(u16::try_from(i).unwrap_or(0));
            let asset = content
                .abilities()
                .any(|(_, a)| a.assets.as_ref().is_some_and(|s| s.of_kind(id)));
            let (fired, empty) = if asset {
                (l.fired.to_string(), l.empty.to_string())
            } else {
                ("—".into(), "—".into())
            };
            let _ = writeln!(
                *s,
                "{:<20} {:<4} {:>6} {:>5} {:>6} {:>6} {:>6}",
                kind.name,
                side_letter(side),
                l.built,
                l.lost,
                fired,
                empty,
                kills
            );
        }
    }
}
