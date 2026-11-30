//! The map store: base terrain, sectors and their borders, destructibles, entry points,
//! each sector's rally point and staging point, the player's structures, and the ground grid derived from
//! them.
//!
//! Loaded once from a validated `MapDef`. Everything at load is integer work on grids
//! (polygons were already rasterized by the importer), so it's identical on every target.
//! Afterwards only `demolish` (destructibles' state) and `build` (structures) change it,
//! and the ground grid is re-derived from it.

mod build;
pub mod def;
mod demolish;
mod destructibles;
mod rows;
pub mod seats;
mod sectors;
pub mod structures;
mod terrain;
mod validate;

pub use build::build;
pub use def::{
    CellArea, DestructibleDef, EntryDef, LegendEntry, MapDef, RallyPointDef, SectorDef,
    StagingPointDef,
};
pub use demolish::demolish;
pub use destructibles::{Destructible, DestructibleKind, DestructibleState, cell_rect};
pub use rows::{symbol_char, write_rows};
pub use seats::Seats;
pub use sectors::{Border, Sector, Sectors};
pub use structures::{Structure, StructureRef, StructureState, Structures};
pub use terrain::{Ground, GroundKind, Stamp, Terrain, derive_ground};
pub use validate::{MAX_SIDE, MapProblem, MapSubject, validate};

use crate::content::Content;
use crate::core::grid::{Cell, Grid};
use crate::core::ids::{DestructibleId, SectorId, StructureId};
use crate::core::math::{Bounds, Scalar, Vec2};

#[derive(Clone, Debug)]
pub struct Map {
    pub name: String,
    pub terrain: Grid<Terrain>,
    pub sectors: Sectors,
    /// Written only by `demolish`.
    destructibles: Vec<Destructible>,
    /// Where soldiers sit in each building. Static.
    seats: Seats,
    pub entries: Vec<Entry>,
    /// One per sector, in sector order. Static.
    rally_points: Vec<RallyPoint>,
    /// Per sector, in sector order: its staging point, if the map has one there. Static.
    staging_points: Vec<Option<RallyPoint>>,
    /// Written only by `build` (and `demolish`: a structure goes with its bridge).
    structures: Structures,
    /// Derived from `terrain`, `destructibles` and `structures`. Rebuilt by `demolish` and
    /// `build`.
    ground: Grid<Ground>,
}

/// Where attackers enter the map.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub at: Vec2,
}

/// A sector's rally point.
#[derive(Clone, Debug, PartialEq)]
pub struct RallyPoint {
    pub name: String,
    pub at: Vec2,
}

impl Map {
    /// Validates `def` (see `validate`) and builds the map from it.
    pub fn load(def: &MapDef) -> Result<Map, Vec<MapProblem>> {
        validate::load(def)
    }

    /// The battlefield's size in meters: `width × cellSize` by `height × cellSize`.
    pub fn bounds(&self) -> Bounds {
        self.terrain.bounds()
    }

    pub fn cell_size(&self) -> Scalar {
        self.terrain.cell_size()
    }

    /// The rally point of `sector`.
    pub fn rally_point(&self, sector: SectorId) -> Vec2 {
        self.rally_points[sector.index()].at
    }

    /// Where the attacker gathers in `sector` before a push: its staging point, or its rally
    /// point when it has none (plan M8, Decision 5).
    pub fn staging_point(&self, sector: SectorId) -> Vec2 {
        self.staging_points[sector.index()]
            .as_ref()
            .map_or_else(|| self.rally_point(sector), |p| p.at)
    }

    /// Each sector's authored staging point, in sector order (`None` where it has none).
    pub fn staging_points(&self) -> &[Option<RallyPoint>] {
        &self.staging_points
    }

    /// Every sector's rally point, in sector order.
    pub fn rally_points(&self) -> &[RallyPoint] {
        &self.rally_points
    }

    pub fn destructible(&self, id: DestructibleId) -> &Destructible {
        &self.destructibles[id.index()]
    }

    /// All destructibles, in file order (index = `DestructibleId`).
    pub fn destructibles(&self) -> &[Destructible] {
        &self.destructibles
    }

    /// The destructible with `id`, if there is one.
    pub fn find_destructible(&self, id: DestructibleId) -> Option<&Destructible> {
        self.destructibles.get(id.index())
    }

    /// A building's garrison seats, in seat order (none for a bridge).
    pub fn seats(&self, building: DestructibleId) -> &[Cell] {
        self.seats.of(building)
    }

    /// The building `id`, if it's a building and still standing.
    pub fn intact_building(&self, id: DestructibleId) -> Option<&Destructible> {
        self.find_destructible(id).filter(|d| {
            matches!(d.kind, DestructibleKind::Building { .. })
                && d.state != DestructibleState::Destroyed
        })
    }

    pub fn ground(&self) -> &Grid<Ground> {
        &self.ground
    }

    /// The structures on the map, in store order.
    pub fn structures(&self) -> &Structures {
        &self.structures
    }

    /// The structure with `id`, if it still stands.
    pub fn structure(&self, id: StructureId) -> Option<&Structure> {
        self.structures.get(id)
    }

    /// The cell containing `pos`, or `None` outside the map. (Unlike `Grid::cell_of`, which
    /// clamps: for movement, outside the map is impassable.)
    pub fn cell_at(&self, pos: Vec2) -> Option<Cell> {
        self.ground.try_cell_of(pos)
    }

    /// The kind of ground at `pos`, or `None` outside the map.
    pub fn ground_kind_at(&self, pos: Vec2) -> Option<GroundKind> {
        self.cell_at(pos).map(|c| self.ground.get(c).kind())
    }

    /// The center of `cell`, m.
    #[allow(clippy::cast_precision_loss)] // map sides are at most 1,024 cells
    pub fn cell_center(&self, cell: Cell) -> Vec2 {
        let size = self.cell_size();
        Vec2 {
            x: (cell.x as Scalar + 0.5) * size,
            y: (cell.y as Scalar + 0.5) * size,
        }
    }

    /// Marks a destructible destroyed, takes down the structures standing on it, and
    /// re-derives the ground. Only `demolish` calls it. Returns the structures taken down.
    fn destroy(&mut self, id: DestructibleId, content: &Content) -> Vec<Structure> {
        let d = &mut self.destructibles[id.index()];
        d.state = DestructibleState::Destroyed;
        let area = d.area;
        let on: Vec<StructureId> = self
            .structures
            .iter()
            .filter(|(_, s)| structures::overlap(s.area, area))
            .map(|(id, _)| id)
            .collect();
        let gone = on
            .into_iter()
            .filter_map(|s| self.structures.remove(s))
            .collect();
        self.rederive(content);
        gone
    }

    /// Re-derives the ground from the terrain, the destructibles and the structures.
    fn rederive(&mut self, content: &Content) {
        let stamps: Vec<Stamp> = self
            .structures
            .iter()
            .filter_map(|(id, s)| {
                content.structure(s.def).ground().map(|kind| Stamp {
                    id,
                    area: s.area,
                    kind,
                })
            })
            .collect();
        self.ground = derive_ground(&self.terrain, &self.destructibles, &stamps);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::math::vec2;
    use crate::testing::river_town;

    #[test]
    fn river_town_loads() {
        let map = Map::load(&river_town()).unwrap();
        assert_eq!(map.name, "River town");
        assert_eq!(map.sectors.len(), 8);
        let bridges = map
            .destructibles()
            .iter()
            .filter(|d| d.kind == DestructibleKind::Bridge)
            .count();
        assert_eq!(bridges, 3);
        assert_eq!(
            map.bounds(),
            Bounds {
                width: 640.0,
                height: 400.0
            }
        );
        assert_eq!(map.entries.len(), 3);
        assert_eq!(map.rally_points().len(), 8);
        for (id, _) in map.sectors.iter() {
            assert_eq!(map.sectors.sector_at(map.rally_point(id)), id);
        }
    }

    #[test]
    fn river_town_has_a_staging_point_in_each_east_sector() {
        let map = Map::load(&river_town()).unwrap();
        let staged: Vec<&str> = map
            .sectors
            .iter()
            .filter(|(id, _)| map.staging_points()[id.index()].is_some())
            .map(|(_, s)| s.name.as_str())
            .collect();
        assert_eq!(staged, ["East fields", "East suburb", "South woods"]);
        for (id, _) in map.sectors.iter() {
            assert_eq!(map.sectors.sector_at(map.staging_point(id)), id);
        }
    }

    #[test]
    fn river_town_banks_border_each_other_only_across_the_river() {
        let map = Map::load(&river_town()).unwrap();
        let named = |name: &str| {
            map.sectors
                .iter()
                .find(|(_, s)| s.name == name)
                .map(|(id, _)| id)
                .unwrap()
        };
        let neighbours =
            |name: &str| -> Vec<SectorId> { map.sectors.neighbours(named(name)).collect() };
        assert!(neighbours("East suburb").contains(&named("Old town")));
        assert!(!neighbours("West road").contains(&named("East fields")));
        assert_eq!(
            map.sectors.sector_at(vec2(638.0, 52.0)),
            named("East fields")
        );
    }
}
