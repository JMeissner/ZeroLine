//! The mission, validated (`MissionSetup::validate`), the phase it's in, and the wave clock.
//! `start_assault` is the only writer of the phase: it turns prep into the assault.
//! `reinforce` is the only writer of the wave clock (`Waves`): it spawns the attacker's
//! waves, the first when the assault starts, the next ones as the clock comes due.
//!
//! The phase changes only two things: which commands `orders` accepts, and whether the
//! waves come. Every other system runs the same in prep and in the assault, so deployed
//! squads walk to their zones and take their posts before the enemy comes.

mod waves;

pub use waves::{Waves, reinforce};

use crate::core::clock::{Duration, Tick};
use crate::core::events::{EventQueue, StartAssault};
use crate::core::grid::{Cell, CellRect, Grid};
use crate::core::ids::{AbilityDefId, DoctrineId, SectorId, StructureDefId, UnitDefId};
use crate::core::math::Vec2;
use crate::forces::{PerSide, Side, SquadOrder};
use crate::output::PresentationEvent;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The player buys and places a defense.
    Prep,
    /// The attack is on, since `since`.
    Assault { since: Tick },
    // M10: Resolved { outcome }
}

impl Phase {
    /// The snapshot's phase code: 0 prep, 1 assault.
    pub fn code(self) -> u32 {
        match self {
            Phase::Prep => 0,
            Phase::Assault { .. } => 1,
        }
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
    pub order: SquadOrder,
}

impl WaveGroup {
    /// The group, arriving at `at`.
    pub fn at(&self, at: Vec2) -> Group {
        Group {
            unit: self.unit,
            side: crate::setup::WAVE_SIDE,
            at,
            count: self.count,
            order: self.order,
        }
    }
}

/// A validated squad group: its unit resolved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Group {
    pub unit: UnitDefId,
    pub side: Side,
    pub at: Vec2,
    pub count: u32,
    pub order: SquadOrder,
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
    /// Each side's rear: where its shaken squads go when it holds no safe sector.
    pub home: PerSide<Vec2>,
    /// The sectors each side holds at the start: supply's sources.
    pub starting: PerSide<Vec<SectorId>>,
    /// The attacker's waves, in order.
    pub waves: Vec<Wave>,
    /// Between waves at momentum 0.
    pub interval: Duration,
    /// Who commands the attacker.
    pub commander: CommanderKind,
    /// What each side may call in during the assault, and its command point income.
    pub abilities: PerSide<SideAbilities>,
}

/// One side's abilities, in the mission's order, and its income. A side without abilities
/// has none and earns nothing (`max` 0).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SideAbilities {
    pub uses: Vec<AbilityDefId>,
    pub points: CommandPointRules,
}

/// A side has `start` points from the beginning and earns one more every `every` of the
/// assault, up to `max`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CommandPointRules {
    pub start: u32,
    pub every: Duration,
    pub max: u32,
}

/// Who commands the attacker: nobody (each wave group carries its own order), or the
/// enemy commander playing a doctrine (plan M8, Decision 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommanderKind {
    Scripted,
    Doctrine(DoctrineId),
}

impl Mission {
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

    /// Whether `side` may use `ability`.
    pub fn grants(&self, side: Side, ability: AbilityDefId) -> bool {
        self.abilities.of(side).uses.contains(&ability)
    }
}

/// Starts the assault if it was asked for (`orders` accepts the request only in prep):
/// switches the phase and pushes `AssaultStarted`. The first wave comes with `reinforce`.
pub fn start_assault(
    phase: &mut Phase,
    requests: &EventQueue<StartAssault>,
    clock: Tick,
    out: &mut EventQueue<PresentationEvent>,
) {
    if requests.is_empty() || *phase != Phase::Prep {
        return;
    }
    *phase = Phase::Assault { since: clock };
    out.push(PresentationEvent::AssaultStarted);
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
        start_assault(&mut w.phase, &requests, clock, &mut out);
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
            [PresentationEvent::AssaultStarted]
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
