//! The mission, validated (`MissionSetup::validate`), the phase it's in, and the wave clock.
//! `start_assault` and `resolve` are the only writers of the phase: the first turns prep
//! into the assault (and reports the defense standing then), the second ends the battle
//! on a verdict of `objectives::judge`.
//! `reinforce` is the only writer of the wave clock (`Waves`) and the attack's fronts
//! (`Fronts`): it spawns the attacker's waves, the first when the assault starts, the next
//! ones as the clock comes due, and those of a listed front once it opens.
//!
//! The phase changes only a few things: which commands `orders` accepts, whether the waves
//! come, and (once resolved) whether the world runs at all. Every other
//! system runs the same in prep and in the assault, so deployed squads walk to their zones
//! and take their posts before the enemy comes.

mod commander;
mod defense;
mod resolve;
mod waves;

pub use commander::{CommanderKind, DoctrinePhase, Until};

pub use defense::{DefenseReads, report_defense};
pub use resolve::{MissionResult, Reads as ResolveReads, resolve, result};
pub use waves::{FrontState, Fronts, Ground, Waves, reinforce};

use crate::core::clock::{Duration, Tick};
use crate::core::events::{EventQueue, StartAssault};
use crate::core::grid::{Cell, CellRect, Grid};
use crate::core::ids::{AbilityDefId, FrontId, SectorId, StructureDefId, UnitDefId};
use crate::core::math::{Scalar, Vec2};
use crate::forces::{PerSide, Side, SquadOrder};
use crate::map::{Footprint, Map};
use crate::objectives::{Objective, Outcome};
use crate::output::PresentationEvent;
use crate::setup::Briefing;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The player buys and places a defense.
    Prep,
    /// The attack is on, since `since`.
    Assault { since: Tick },
    /// The battle was decided at `at` (the end of the deciding tick): the world stops.
    Resolved {
        since: Tick,
        at: Tick,
        outcome: Outcome,
    },
}

impl Phase {
    /// The snapshot's phase code: 0 prep, 1 assault, 2 resolved.
    pub fn code(self) -> u32 {
        match self {
            Phase::Prep => 0,
            Phase::Assault { .. } => 1,
            Phase::Resolved { .. } => 2,
        }
    }

    /// Whether the battle is over.
    pub fn resolved(self) -> bool {
        matches!(self, Phase::Resolved { .. })
    }
}

/// One wave of the attack: its groups, spawned together.
#[derive(Clone, Debug, PartialEq)]
pub struct Wave {
    pub groups: Vec<WaveGroup>,
}

/// A validated wave group: its unit and entry resolved. Always the attacker's. Its order is
/// `Hold` when a doctrine commands the attack.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaveGroup {
    pub unit: UnitDefId,
    pub count: u32,
    /// Index into the map's entries.
    pub entry: usize,
    /// Every entry it may arrive at (bit `i`: entry `i`): its own, and with a doctrine,
    /// those the commander may send it to instead.
    pub entries: u64,
    pub order: SquadOrder,
    /// The front of its entry.
    pub front: FrontId,
}

impl WaveGroup {
    /// The group, arriving at `at` and facing `faces`.
    pub fn at(&self, at: Vec2, faces: Vec2) -> Group {
        Group {
            unit: self.unit,
            side: crate::setup::WAVE_SIDE,
            at,
            faces,
            count: self.count,
            order: self.order,
            front: self.front,
        }
    }
}

/// A validated squad group: its unit resolved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Group {
    pub unit: UnitDefId,
    pub side: Side,
    pub at: Vec2,
    /// The point its agents face as they spawn: where it's headed, so a column doesn't
    /// start sideways.
    pub faces: Vec2,
    pub count: u32,
    pub order: SquadOrder,
    /// The attack's front its squads belong to (`FrontId::MAIN` for all but waves of a
    /// listed front).
    pub front: FrontId,
}

/// The mission's rules, fixed at load. A mission that starts in the assault has no budget,
/// no deployment area and nothing for sale.
#[derive(Clone, Debug)]
pub struct Mission {
    /// The side `PlayerId(0)` commands.
    pub player: Side,
    /// The phase the mission starts in.
    pub opens: Phase,
    /// The prep budget.
    pub budget: u32,
    /// The sectors the player may deploy and build in (the catalog lists them).
    pub deploy_sectors: Vec<SectorId>,
    /// Per map cell: inside the deployment area. Derived from `deploy_sectors` at load.
    pub deploy: Grid<bool>,
    pub units: Vec<UnitDefId>,
    pub structures: Vec<StructureDefId>,
    /// The most of a structure for sale the player may have at once (built or a site), in
    /// `structures`' order; one not listed has no limit but the budget.
    pub limits: Vec<(StructureDefId, u32)>,
    /// The most squads of a unit for sale the player may have standing, in `units`' order.
    pub unit_limits: Vec<(UnitDefId, u32)>,
    /// The player's command post, if the mission has one (plan M24).
    pub command_post: Option<CommandPost>,
    /// What each side starts with, what kills pay, and how many squads may stand.
    pub supplies: SuppliesRules,
    /// Each side's rear: where its shaken squads go when it holds no safe sector.
    pub home: PerSide<Vec2>,
    /// The sectors each side holds at the start: supply's sources.
    pub starting: PerSide<Vec<SectorId>>,
    /// The attacker's waves, in order.
    pub waves: Vec<Wave>,
    /// Between waves at momentum 0.
    pub interval: Duration,
    /// The attack's fronts after the main one (`FrontId(i + 1)`), each closed until its
    /// sector falls.
    pub fronts: Vec<FrontRule>,
    /// Who commands the attacker.
    pub commander: CommanderKind,
    /// What each side may call in during the assault.
    pub abilities: PerSide<SideAbilities>,
    /// The mission's name and text.
    pub briefing: Option<Briefing>,
    /// What wins and loses the battle; a mission without one never ends on its own.
    pub objective: Option<Objective>,
}

/// A command post the mission places at the start: losing it loses the mission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandPost {
    pub def: StructureDefId,
    pub side: Side,
    pub footprint: Footprint,
}

/// The mission's rules for Supplies (plan M24).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SuppliesRules {
    /// What each side has at the start: the player its prep budget.
    pub start: PerSide<u32>,
    /// The share of a soldier's worth (`Unit::value`) killing him pays.
    pub bounty: Scalar,
    /// The most squads a side may have standing for it to buy another in the assault.
    pub max_squads: PerSide<u32>,
}

/// A front of the attack after the main one: its waves are held until the attacker takes
/// `opens`, then come in at its entries, and its squads are commanded as their own effort.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrontRule {
    pub opens: SectorId,
}

/// One side's abilities, in the mission's order, and the air entries its planes fly from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SideAbilities {
    pub uses: Vec<AbilityDefId>,
    /// Indices into the map's air entries (plan M15, Decision 7).
    pub air_entries: Vec<usize>,
    /// What its paratroopers are (plan M22); none: what the ability drops.
    pub paratroopers: Option<UnitDefId>,
}

impl Mission {
    /// `side`'s air entry nearest `at`: where its planes to there come from (the first of
    /// equals).
    pub fn air_entry(&self, side: Side, at: Vec2, map: &Map) -> Option<Vec2> {
        let mut best: Option<Vec2> = None;
        for &i in &self.abilities.of(side).air_entries {
            let p = map.air_entries.get(i)?.at;
            if best.is_none_or(|b| (p - at).length_squared() < (b - at).length_squared()) {
                best = Some(p);
            }
        }
        best
    }

    /// Whether every cell of `area` is inside the deployment area.
    pub fn can_deploy(&self, area: CellRect) -> bool {
        (area.min.y..=area.max.y).all(|y| {
            (area.min.x..=area.max.x).all(|x| {
                let cell = Cell { x, y };
                x < self.deploy.width() && y < self.deploy.height() && *self.deploy.get(cell)
            })
        })
    }

    pub fn sells_unit(&self, unit: UnitDefId) -> bool {
        self.units.contains(&unit)
    }

    pub fn sells_structure(&self, structure: StructureDefId) -> bool {
        self.structures.contains(&structure)
    }

    /// The most of `structure` the player may have at once; `None` when only the budget
    /// limits it.
    pub fn limit(&self, structure: StructureDefId) -> Option<u32> {
        self.limits
            .iter()
            .find(|(s, _)| *s == structure)
            .map(|&(_, most)| most)
    }

    /// The most squads of `unit` the player may have standing; `None` without a limit.
    pub fn unit_limit(&self, unit: UnitDefId) -> Option<u32> {
        self.unit_limits
            .iter()
            .find(|(u, _)| *u == unit)
            .map(|&(_, most)| most)
    }

    /// Whether `side` may use `ability`.
    pub fn grants(&self, side: Side, ability: AbilityDefId) -> bool {
        self.abilities.of(side).uses.contains(&ability)
    }
}

/// Starts the assault if it was asked for (`orders` accepts the request only in prep):
/// switches the phase and pushes `AssaultStarted`, and `Defense` with the player's defense
/// standing now. The first wave comes with `reinforce`.
pub fn start_assault(
    phase: &mut Phase,
    requests: &EventQueue<StartAssault>,
    clock: Tick,
    defense: &defense::DefenseReads<'_>,
    out: &mut EventQueue<PresentationEvent>,
) {
    if requests.is_empty() || *phase != Phase::Prep {
        return;
    }
    *phase = Phase::Assault { since: clock };
    out.push(PresentationEvent::AssaultStarted);
    out.push(PresentationEvent::Defense {
        defense: report_defense(defense),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::events::EventQueue;
    use crate::testing::TestWorld;

    fn run(w: &mut crate::world::World, requested: bool, clock: Tick) -> Vec<PresentationEvent> {
        let mut requests = EventQueue::default();
        if requested {
            requests.push(StartAssault);
        }
        let mut out = EventQueue::default();
        let reads = DefenseReads {
            side: w.mission.player,
            zones: &w.zones,
            squads: &w.forces.squads,
            rosters: &w.rosters,
            deploying: &EventQueue::default(),
            map: &w.map,
            content: &w.content,
            sold: &w.mission.structures,
        };
        start_assault(&mut w.phase, &requests, clock, &reads, &mut out);
        out.drain().collect()
    }

    #[test]
    fn starting_the_assault_switches_the_phase_once() {
        let mut w = TestWorld::new()
            .prep(1000, crate::testing::rect(0, 0, 10, 25))
            .build();
        assert_eq!(w.phase, Phase::Prep);
        assert_eq!(run(&mut w, false, Tick(3)), []);
        assert_eq!(
            run(&mut w, true, Tick(4)),
            [
                PresentationEvent::AssaultStarted,
                PresentationEvent::Defense {
                    defense: crate::setup::Defense::default()
                }
            ]
        );
        assert_eq!(w.phase, Phase::Assault { since: Tick(4) });
        // A second request does nothing (`orders` rejects it before it gets here).
        assert_eq!(run(&mut w, true, Tick(5)), []);
        assert_eq!(w.phase, Phase::Assault { since: Tick(4) });
    }

    #[test]
    fn the_deployment_area_is_a_cell_lookup() {
        let w = TestWorld::new()
            .prep(1000, crate::testing::rect(0, 0, 10, 25))
            .build();
        let rect = |x0, y0, x1, y1| CellRect {
            min: Cell { x: x0, y: y0 },
            max: Cell { x: x1, y: y1 },
        };
        assert!(w.mission.can_deploy(rect(0, 0, 9, 24)));
        assert!(!w.mission.can_deploy(rect(8, 0, 10, 0)));
        assert!(!w.mission.can_deploy(rect(0, 24, 0, 25)));
    }
}
