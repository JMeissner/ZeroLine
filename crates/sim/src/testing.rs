//! Test helpers: `TestMap`, `TestContent` and `TestWorld` builders, grown by each milestone.

mod map;

pub use map::TestMap;

use crate::content::{
    BehaviorDef, CombatDef, Content, ContentDef, MovementDef, OrdersDef, StructureDef, UnitDef,
    WeaponDef,
};
use crate::core::clock::Tick;
use crate::core::events::EventQueue;
use crate::core::grid::{Cell, Grid};
use crate::core::math::{Scalar, Vec2, vec2};
use crate::forces::{Agent, PerSide, Side, Squad, SquadOrder};
use crate::map::{CellArea, Map, MapDef};
use crate::mission::{Mission, Phase};
use crate::movement::flow_fields;
use crate::orders::Command;
use crate::output::TickOutput;
use crate::setup::{MissionSetup, SquadGroup};
use crate::world::World;

pub fn at(x: Scalar, y: Scalar) -> Vec2 {
    vec2(x, y)
}

/// Rally points for tests that don't need them to be anywhere in particular.
pub const RALLY: PerSide<Vec2> = PerSide {
    defender: Vec2 { x: 1.0, y: 1.0 },
    attacker: Vec2 { x: 3.0, y: 1.0 },
};

/// A cell rectangle: top-left cell and size.
pub fn rect(x: u32, y: u32, width: u32, height: u32) -> CellArea {
    CellArea {
        x,
        y,
        width,
        height,
    }
}

/// The shipped content (`content/{units,weapons,movement,combat,behavior,structures,
/// orders}.json`), as read.
pub fn shipped_content_def() -> ContentDef {
    ContentDef {
        units: serde_json::from_str(include_str!("../../../content/units.json"))
            .expect("units.json parses"),
        weapons: shipped_weapons(),
        movement: shipped_movement(),
        combat: shipped_combat(),
        behavior: shipped_behavior(),
        structures: shipped_structures(),
        orders: shipped_orders(),
    }
}

fn shipped_structures() -> Vec<StructureDef> {
    serde_json::from_str(include_str!("../../../content/structures.json"))
        .expect("structures.json parses")
}

fn shipped_orders() -> OrdersDef {
    serde_json::from_str(include_str!("../../../content/orders.json")).expect("orders.json parses")
}

fn shipped_behavior() -> BehaviorDef {
    serde_json::from_str(include_str!("../../../content/behavior.json"))
        .expect("behavior.json parses")
}

fn shipped_movement() -> MovementDef {
    serde_json::from_str(include_str!("../../../content/movement.json"))
        .expect("movement.json parses")
}

fn shipped_weapons() -> Vec<WeaponDef> {
    serde_json::from_str(include_str!("../../../content/weapons.json"))
        .expect("weapons.json parses")
}

fn shipped_combat() -> CombatDef {
    serde_json::from_str(include_str!("../../../content/combat.json")).expect("combat.json parses")
}

/// The shipped content, loaded.
pub fn shipped_content() -> Content {
    Content::load(&shipped_content_def()).expect("shipped content is valid")
}

/// The demo scenario (`content/debug/river-crossing.json`).
pub fn river_crossing() -> MissionSetup {
    serde_json::from_str(include_str!("../../../content/debug/river-crossing.json"))
        .expect("river-crossing.json parses")
}

/// One attacking squad group that holds.
pub fn group(unit: &str, at: Vec2, count: u32) -> SquadGroup {
    SquadGroup {
        unit: unit.into(),
        side: Side::Attacker,
        at,
        count,
        order: SquadOrder::Hold,
    }
}

/// Builds a `ContentDef` with the shipped movement classes (`foot`, `vehicle`), weapons and
/// combat rules, and the units given: `TestContent::new().unit("soldier", "foot").build()`.
/// Units have 4 soldiers at 2 m/s with a 0.4 m radius, 100 health, no armor, 140 m sight,
/// a rifle, nerve 1, an 8 m cover search, cost 100, and can garrison; tests change what they
/// need on the built def. Without any `unit`, there's one, `soldier`. The structures and
/// order limits are the shipped ones.
pub struct TestContent {
    units: Vec<UnitDef>,
}

impl TestContent {
    pub fn new() -> TestContent {
        TestContent { units: Vec::new() }
    }

    pub fn unit(mut self, id: &str, movement: &str) -> TestContent {
        let mut name = id.replace('_', " ");
        if let Some(first) = name.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        self.units.push(UnitDef {
            id: id.into(),
            name,
            squad_size: 4,
            speed: 2.0,
            movement: movement.into(),
            radius: 0.4,
            health: 100.0,
            armor: 0,
            sight: 140.0,
            weapon: "rifle".into(),
            nerve: 1.0,
            cover: 8.0,
            garrison: true,
            cost: 100,
        });
        self
    }

    pub fn build(self) -> ContentDef {
        let units = if self.units.is_empty() {
            TestContent::new().unit("soldier", "foot").units
        } else {
            self.units
        };
        ContentDef {
            units,
            weapons: shipped_weapons(),
            movement: shipped_movement(),
            combat: shipped_combat(),
            behavior: shipped_behavior(),
            structures: shipped_structures(),
            orders: shipped_orders(),
        }
    }
}

/// The shipped River town map (`content/maps/river-town.json`).
pub fn river_town() -> MapDef {
    serde_json::from_str(include_str!("../../../content/maps/river-town.json"))
        .expect("river-town.json parses")
}

/// Builds a `World` by hand:
/// `TestWorld::new().squad("soldier", Side::Defender, SquadOrder::Hold, &[at(10.0, 10.0)]).build()`.
///
/// The default content has a foot unit `soldier` and a vehicle `jeep` (2 m/s, 1.5 m radius,
/// no cover search, can't garrison);
/// the default map is open, 25 × 25 cells of 2 m. The rally points default to the middle of
/// the map's west edge (defender) and east edge (attacker). The world starts in the assault
/// with the defender as the player, unless `prep` says otherwise.
pub struct TestWorld {
    map: TestMap,
    content: ContentDef,
    seed: u64,
    squads: Vec<(String, Side, SquadOrder, Vec<Vec2>)>,
    rally: [Option<Vec2>; 2],
    /// Budget and deployment area, for a world that starts in prep.
    prep: Option<(u32, CellArea)>,
}

impl TestWorld {
    pub fn new() -> TestWorld {
        let mut content = TestContent::new()
            .unit("soldier", "foot")
            .unit("jeep", "vehicle")
            .build();
        content.units[1].radius = 1.5;
        content.units[1].cover = 0.0;
        content.units[1].garrison = false;
        TestWorld {
            map: TestMap::open(25, 25),
            content,
            seed: 1,
            squads: Vec::new(),
            rally: [None; 2],
            prep: None,
        }
    }

    /// Starts in prep, with `budget`, deploying in `area`, everything for sale.
    pub fn prep(mut self, budget: u32, area: CellArea) -> TestWorld {
        self.prep = Some((budget, area));
        self
    }

    /// With the shipped content (`rifle_squad`, `mg_team`, …) instead of the test units.
    pub fn shipped() -> TestWorld {
        TestWorld {
            content: shipped_content_def(),
            ..TestWorld::new()
        }
    }

    pub fn rally(mut self, side: Side, at: Vec2) -> TestWorld {
        self.rally[side as usize] = Some(at);
        self
    }

    pub fn seed(mut self, seed: u64) -> TestWorld {
        self.seed = seed;
        self
    }

    pub fn map(mut self, map: TestMap) -> TestWorld {
        self.map = map;
        self
    }

    /// Changes the content in place (`|c| c.movement.steering.separation_strength = 0.0`).
    pub fn tune(mut self, change: impl FnOnce(&mut ContentDef)) -> TestWorld {
        change(&mut self.content);
        self
    }

    /// One squad of `unit` with an agent at each of `agents` (facing east).
    pub fn squad(
        mut self,
        unit: &str,
        side: Side,
        order: SquadOrder,
        agents: &[Vec2],
    ) -> TestWorld {
        self.squads
            .push((unit.into(), side, order, agents.to_vec()));
        self
    }

    pub fn build(self) -> World {
        let content = Content::load(&self.content).expect("test content is valid");
        let map = Map::load(&self.map.build()).expect("test map is valid");
        let bounds = map.bounds();
        let edge = |x: Scalar| vec2(x, bounds.height / 2.0);
        let rally = PerSide {
            defender: self.rally[0].unwrap_or_else(|| edge(1.0)),
            attacker: self.rally[1].unwrap_or_else(|| edge(bounds.width - 1.0)),
        };
        let mission = test_mission(&content, &map, self.prep);
        let mut w = World::new(content, map, mission, rally, self.seed);
        for (unit, side, order, agents) in self.squads {
            let unit = w.content.unit_id(&unit).expect("a test unit");
            let squad = w.forces.squads.spawn(Squad::new(unit, side, order));
            let health = w.content.unit(unit).health;
            for pos in agents {
                w.forces.agents.spawn(Agent::new(squad, pos, 0.0, health));
            }
        }
        refresh(&mut w);
        w
    }
}

/// A mission for a test world: the defender plays; in prep with the budget and area given
/// (everything for sale), or in the assault.
fn test_mission(content: &Content, map: &Map, prep: Option<(u32, CellArea)>) -> Mission {
    let (w, h) = (map.terrain.width(), map.terrain.height());
    let mut deploy = Grid::new(w, h, map.cell_size(), false);
    let (opens, budget) = match prep {
        Some((budget, area)) => {
            for y in area.y..(area.y + area.height).min(h) {
                for x in area.x..(area.x + area.width).min(w) {
                    *deploy.get_mut(Cell { x, y }) = true;
                }
            }
            (Phase::Prep, budget)
        }
        None => (Phase::Assault { since: Tick(0) }, 0),
    };
    Mission {
        player: Side::Defender,
        opens,
        budget,
        deploy_sectors: Vec::new(),
        deploy,
        units: content.units().map(|(id, _)| id).collect(),
        structures: content.structures().map(|(id, _)| id).collect(),
        attack: Vec::new(),
    }
}

/// Rebuilds the derived stores after a test changed the world by hand (orders, states,
/// positions): flow fields, the spatial hash, rosters, and the fog.
pub fn refresh(w: &mut World) {
    flow_fields::update(
        &mut w.flow_fields,
        &w.map,
        &w.content,
        &w.forces.squads,
        &w.rally,
        &w.zones,
        &EventQueue::default(),
    );
    w.spatial.rebuild(w.forces.bodies(&w.content));
    w.rosters.rebuild(&w.forces.agents);
    crate::vision::init(
        &mut w.vision,
        &w.map,
        &w.forces.squads,
        &w.rosters,
        &w.behavior.stances,
        &w.content,
    );
}

/// Every squad's summary (status, centroid), as the snapshot derives them.
pub fn summaries(
    w: &World,
) -> slotmap::SecondaryMap<crate::core::ids::SquadId, crate::behavior::SquadSummary> {
    crate::behavior::summarize(&crate::behavior::Picture {
        agents: &w.forces.agents,
        squads: &w.forces.squads,
        stances: &w.behavior.stances,
        fields: &w.flow_fields,
        map: &w.map,
        content: &w.content,
        rally: &w.rally,
        zones: &w.zones,
    })
}

/// Runs one full tick of `w`.
pub fn step(w: &mut World, commands: &[Command]) -> TickOutput {
    crate::pipeline::step(w, commands)
}
