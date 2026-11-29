//! The map store: base terrain, sectors and their borders, destructibles, entry points,
//! and the ground grid derived from them.
//!
//! Loaded once from a validated `MapDef`. Everything at load is integer work on grids
//! (polygons were already rasterized by the importer), so it's identical on every target.
//! Nothing here changes during a battle yet; M3's `demolish` will be the first writer.

pub mod def;
mod destructibles;
mod rows;
mod sectors;
mod terrain;
mod validate;

pub use def::{CellArea, DestructibleDef, EntryDef, LegendEntry, MapDef, SectorDef};
pub use destructibles::{Destructible, DestructibleKind, DestructibleState};
pub use rows::{symbol_char, write_rows};
pub use sectors::{Border, Sector, Sectors};
pub use terrain::{Ground, Terrain, derive_ground};
pub use validate::{MAX_SIDE, MapProblem, MapSubject, validate};

use crate::core::grid::Grid;
use crate::core::ids::DestructibleId;
use crate::core::math::{Bounds, Scalar, Vec2};

#[derive(Clone, Debug)]
pub struct Map {
    pub name: String,
    pub terrain: Grid<Terrain>,
    pub sectors: Sectors,
    pub destructibles: Vec<Destructible>,
    pub entries: Vec<Entry>,
    /// Derived from `terrain` and `destructibles`. Rebuilt when a destructible changes (M3).
    pub ground: Grid<Ground>,
}

/// Where attackers enter the map.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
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

    pub fn destructible(&self, id: DestructibleId) -> &Destructible {
        &self.destructibles[id.index()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::ids::SectorId;
    use crate::core::math::vec2;
    use crate::testing::river_town;

    #[test]
    fn river_town_loads() {
        let map = Map::load(&river_town()).unwrap();
        assert_eq!(map.name, "River town");
        assert_eq!(map.sectors.len(), 8);
        let bridges = map
            .destructibles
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
