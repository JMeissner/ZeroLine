//! The mission, validated (`MissionSetup::validate`), and the phase it's in. The only
//! writer of the phase: `start_assault` turns prep into the assault and spawns the attack.
//!
//! The phase changes only two things: which commands `orders` accepts, and when the attack
//! spawns. Every other system runs the same in prep and in the assault, so deployed squads
//! walk to their zones and take their posts before the enemy comes.

use crate::content::Content;
use crate::core::clock::Tick;
use crate::core::events::{EventQueue, StartAssault};
use crate::core::grid::{Cell, CellRect, Grid};
use crate::core::ids::{SectorId, StructureDefId, UnitDefId};
use crate::core::math::Vec2;
use crate::core::rng::Rng;
use crate::forces::{Forces, Side, SquadOrder};
use crate::map::Map;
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
    /// Spawned when the assault starts.
    pub attack: Vec<Group>,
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
}

/// Starts the assault if it was asked for (`orders` accepts the request only in prep):
/// switches the phase, spawns the mission's attack, and pushes `AssaultStarted`.
#[allow(clippy::too_many_arguments)] // the stores starting the assault touches, spelled out
pub fn start_assault(
    phase: &mut Phase,
    mission: &Mission,
    content: &Content,
    map: &Map,
    requests: &EventQueue<StartAssault>,
    clock: Tick,
    rng: &mut Rng,
    forces: &mut Forces,
    out: &mut EventQueue<PresentationEvent>,
) {
    if requests.is_empty() || *phase != Phase::Prep {
        return;
    }
    *phase = Phase::Assault { since: clock };
    // The room for the attack was checked at load, on a map without structures; a group
    // that no longer fits spawns what it can.
    let _ = crate::forces::spawn_groups(&mission.attack, "start.attack", content, map, rng, forces);
    out.push(PresentationEvent::AssaultStarted);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::events::EventQueue;
    use crate::core::math::vec2;
    use crate::testing::{TestWorld, at};

    fn attack(w: &mut crate::world::World) {
        let unit = w.content.unit_id("soldier").unwrap();
        w.mission.attack = vec![Group {
            unit,
            side: Side::Attacker,
            at: at(40.0, 25.0),
            count: 2,
            order: SquadOrder::MoveTo {
                to: vec2(5.0, 25.0),
            },
        }];
    }

    fn run(w: &mut crate::world::World, requested: bool, clock: Tick) -> Vec<PresentationEvent> {
        let mut requests = EventQueue::default();
        if requested {
            requests.push(StartAssault);
        }
        let mut out = EventQueue::default();
        start_assault(
            &mut w.phase,
            &w.mission,
            &w.content,
            &w.map,
            &requests,
            clock,
            &mut w.rng,
            &mut w.forces,
            &mut out,
        );
        out.drain().collect()
    }

    #[test]
    fn starting_the_assault_spawns_the_attack_once() {
        let mut w = TestWorld::new()
            .prep(1000, crate::testing::rect(0, 0, 10, 25))
            .build();
        attack(&mut w);
        assert_eq!(w.phase, Phase::Prep);
        assert_eq!(run(&mut w, false, Tick(3)), []);
        assert_eq!(w.forces.squads.len(), 0);
        assert_eq!(
            run(&mut w, true, Tick(4)),
            [PresentationEvent::AssaultStarted]
        );
        assert_eq!(w.phase, Phase::Assault { since: Tick(4) });
        assert_eq!(w.forces.squads.len(), 2);
        assert_eq!(w.forces.agents.len(), 8);
        // A second request does nothing (`orders` rejects it before it gets here).
        assert_eq!(run(&mut w, true, Tick(5)), []);
        assert_eq!(w.forces.squads.len(), 2);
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
