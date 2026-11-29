//! Test helpers: `TestMap`, `TestContent` and `TestWorld` builders, grown by each milestone.

use crate::content::{CombatDef, Content, ContentDef, MovementDef, UnitDef, WeaponDef};
use crate::core::events::EventQueue;
use crate::core::math::{Scalar, Vec2, vec2};
use crate::forces::{Agent, Side, Squad, SquadOrder};
use crate::map::{
    CellArea, DestructibleDef, EntryDef, LegendEntry, Map, MapDef, SectorDef, Terrain,
};
use crate::movement::flow_fields;
use crate::orders::Command;
use crate::output::TickOutput;
use crate::setup::{Setup, SquadGroup};
use crate::world::World;

pub fn at(x: Scalar, y: Scalar) -> Vec2 {
    vec2(x, y)
}

/// A cell rectangle: top-left cell and size.
pub fn rect(x: u32, y: u32, width: u32, height: u32) -> CellArea {
    CellArea {
        x,
        y,
        width,
        height,
    }
}

/// The shipped content (`content/{units,weapons,movement,combat}.json`), as read.
pub fn shipped_content_def() -> ContentDef {
    ContentDef {
        units: serde_json::from_str(include_str!("../../../content/units.json"))
            .expect("units.json parses"),
        weapons: shipped_weapons(),
        movement: shipped_movement(),
        combat: shipped_combat(),
    }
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
pub fn river_crossing() -> Setup {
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
/// Units have 4 soldiers at 2 m/s with a 0.4 m radius, 100 health, no armor, 140 m sight and
/// a rifle; tests change what they need on the built def. Without any `unit`, there's one,
/// `soldier`.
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
        }
    }
}

/// The shipped River town map (`content/maps/river-town.json`).
pub fn river_town() -> MapDef {
    serde_json::from_str(include_str!("../../../content/maps/river-town.json"))
        .expect("river-town.json parses")
}

/// The symbols test maps use: `.` open, `=` road, `T` forest, `~` water, `f` ford, `^` hill.
const LEGEND: [(&str, Terrain); 6] = [
    (".", Terrain::Open),
    ("=", Terrain::Road),
    ("T", Terrain::Forest),
    ("~", Terrain::Water),
    ("f", Terrain::Ford),
    ("^", Terrain::Hill),
];

/// Builds a `MapDef` from rows:
/// `TestMap::rows(&["..~~..", "..~~.."]).sectors(&["AA~BBB", …]).bridge("B1", rect(2, 0, 2, 2)).build()`.
///
/// Sectors are named `Sector A`, `Sector B`, … in order of first appearance. Without
/// `sectors`, the whole map is sector A. Without `entry`, there's one entry, `Entry`, at the
/// center of the first cell that isn't water.
#[derive(Clone)]
pub struct TestMap {
    cell_size: Scalar,
    terrain: Vec<String>,
    sectors: Option<Vec<String>>,
    destructibles: Vec<DestructibleDef>,
    entries: Vec<EntryDef>,
}

impl TestMap {
    pub fn rows(rows: &[&str]) -> TestMap {
        TestMap {
            cell_size: 2.0,
            terrain: rows.iter().map(|r| (*r).to_owned()).collect(),
            sectors: None,
            destructibles: Vec::new(),
            entries: Vec::new(),
        }
    }

    /// An open map of `width × height` cells (2 m each).
    pub fn open(width: usize, height: usize) -> TestMap {
        let row = ".".repeat(width);
        TestMap::rows(&vec![row.as_str(); height])
    }

    pub fn sectors(mut self, rows: &[&str]) -> TestMap {
        self.sectors = Some(rows.iter().map(|r| (*r).to_owned()).collect());
        self
    }

    pub fn bridge(mut self, name: &str, area: CellArea) -> TestMap {
        self.destructibles.push(DestructibleDef::Bridge {
            name: name.into(),
            area,
            hp: 100.0,
        });
        self
    }

    pub fn building(mut self, name: &str, area: CellArea, capacity: u32) -> TestMap {
        self.destructibles.push(DestructibleDef::Building {
            name: name.into(),
            area,
            hp: 100.0,
            capacity,
        });
        self
    }

    pub fn entry(mut self, name: &str, at: Vec2) -> TestMap {
        self.entries.push(EntryDef {
            name: name.into(),
            at,
        });
        self
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)] // test maps are tiny
    pub fn build(self) -> MapDef {
        let width = self.terrain.first().map_or(0, |r| r.chars().count()) as u32;
        let height = self.terrain.len() as u32;
        let sector_grid = self
            .sectors
            .unwrap_or_else(|| vec!["A".repeat(width as usize); height as usize]);
        let mut keys: Vec<char> = Vec::new();
        for c in sector_grid.iter().flat_map(|r| r.chars()) {
            if !keys.contains(&c) {
                keys.push(c);
            }
        }
        let entries = if self.entries.is_empty() {
            let first_dry = self
                .terrain
                .iter()
                .flat_map(|r| r.chars())
                .position(|c| c != '~')
                .unwrap_or(0);
            let (x, y) = (
                first_dry % width.max(1) as usize,
                first_dry / width.max(1) as usize,
            );
            vec![EntryDef {
                name: "Entry".into(),
                at: vec2(
                    (x as Scalar + 0.5) * self.cell_size,
                    (y as Scalar + 0.5) * self.cell_size,
                ),
            }]
        } else {
            self.entries
        };
        MapDef {
            name: "Test map".into(),
            cell_size: self.cell_size,
            width,
            height,
            legend: LEGEND
                .iter()
                .map(|&(symbol, terrain)| LegendEntry {
                    symbol: symbol.into(),
                    terrain,
                })
                .collect(),
            terrain: self.terrain,
            sectors: keys
                .into_iter()
                .map(|k| SectorDef {
                    key: k.to_string(),
                    name: format!("Sector {k}"),
                })
                .collect(),
            sector_grid,
            destructibles: self.destructibles,
            entries,
        }
    }
}

/// Builds a `World` by hand:
/// `TestWorld::new().squad("soldier", Side::Defender, SquadOrder::Hold, &[at(10.0, 10.0)]).build()`.
///
/// The default content has a foot unit `soldier` and a vehicle `jeep` (2 m/s, 1.5 m radius);
/// the default map is open, 25 × 25 cells of 2 m.
pub struct TestWorld {
    map: TestMap,
    content: ContentDef,
    seed: u64,
    squads: Vec<(String, Side, SquadOrder, Vec<Vec2>)>,
}

impl TestWorld {
    pub fn new() -> TestWorld {
        let mut content = TestContent::new()
            .unit("soldier", "foot")
            .unit("jeep", "vehicle")
            .build();
        content.units[1].radius = 1.5;
        TestWorld {
            map: TestMap::open(25, 25),
            content,
            seed: 1,
            squads: Vec::new(),
        }
    }

    /// With the shipped content (`rifle_squad`, `mg_team`, …) instead of the test units.
    pub fn shipped() -> TestWorld {
        TestWorld {
            content: shipped_content_def(),
            ..TestWorld::new()
        }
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
        let mut w = World::new(content, map, self.seed);
        for (unit, side, order, agents) in self.squads {
            let unit = w.content.unit_id(&unit).expect("a test unit");
            let squad = w.forces.squads.spawn(Squad { unit, side, order });
            let health = w.content.unit(unit).health;
            for pos in agents {
                w.forces.agents.spawn(Agent::new(squad, pos, 0.0, health));
            }
        }
        flow_fields::update(
            &mut w.flow_fields,
            &w.map,
            &w.content,
            &w.forces.squads,
            &EventQueue::default(),
        );
        w.spatial.rebuild(w.forces.bodies(&w.content));
        w.rosters.rebuild(&w.forces.agents);
        crate::vision::init(
            &mut w.vision,
            &w.map,
            &w.forces.squads,
            &w.rosters,
            &w.content,
        );
        w
    }
}

/// Runs one full tick of `w`.
pub fn step(w: &mut World, commands: &[Command]) -> TickOutput {
    crate::pipeline::step(w, commands)
}
