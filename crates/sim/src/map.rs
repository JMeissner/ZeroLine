//! The map store: base terrain, sectors and their borders, destructibles, entry points,
//! each sector's rally point and staging point, the player's structures, and the ground grid derived from
//! them.
//!
//! Loaded once from a validated `MapDef`. Everything at load is integer work on grids
//! (polygons were already rasterized by the importer), so it's identical on every target.
//! Afterwards only `demolish` (destructibles' state) and `build` (structures) change it,
//! and the ground grid is re-derived from it.

mod build;
mod crush;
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
pub use crush::crush;
pub use def::{
    AirEntryDef, CellArea, DestructibleDef, EntryDef, LegendEntry, MapDef, RallyPointDef,
    SectorDef, StagingPointDef,
};
pub use demolish::demolish;
pub use destructibles::{Destructible, DestructibleKind, DestructibleState, cell_rect};
pub use rows::{symbol_char, write_rows};
pub use seats::Seats;
pub use sectors::{Border, Sector, Sectors, Touch};
pub use structures::{Footprint, Structure, StructureRef, StructureState, Structures};
pub use terrain::{Ground, GroundKind, Stamp, Terrain, derive_ground};
pub use validate::{MAX_SIDE, MapProblem, MapSubject, validate};

use crate::content::Content;
use crate::core::grid::{Cell, Grid};
use crate::core::ids::{DestructibleId, SectorId, StructureId};
use crate::core::math::{Bounds, Scalar, Vec2};
use crate::forces::Side;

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
    /// Where aircraft fly in from (plan M15, Decision 7). Static.
    pub air_entries: Vec<Entry>,
    /// One per sector, in sector order. Static.
    rally_points: Vec<RallyPoint>,
    /// Per sector, in sector order: its staging point, if the map has one there. Static.
    staging_points: Vec<Option<RallyPoint>>,
    /// Written only by `build` (and `demolish`: a structure goes with its bridge).
    structures: Structures,
    /// Derived from `terrain`, `destructibles` and `structures`. Rebuilt by `demolish` and
    /// `build`.
    ground: Grid<Ground>,
    /// How many cells past a bridge's end its wiring spot is (`bridge_ends`): one free
    /// cell beyond the blast (`clear_of_blast`). Static.
    standoff: u32,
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

    /// The destructible named `name`, if there is one.
    pub fn destructible_named(&self, name: &str) -> Option<DestructibleId> {
        self.destructibles
            .iter()
            .position(|d| d.name == name)
            .and_then(|i| u16::try_from(i).ok())
            .map(DestructibleId)
    }

    /// Puts the wiring spots past the reach of a demolition's blast, `margin` m beyond a
    /// bridge (plan M11.2, Decision 4): the spot is one free cell beyond the cells the
    /// blast touches, so engineers who wired a bridge live through blowing it. Called once,
    /// when the world is made.
    #[must_use]
    pub fn clear_of_blast(mut self, margin: Scalar) -> Map {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a few cells
        let touched = (margin / self.cell_size()).ceil().max(0.0) as u32;
        self.standoff = touched + 2;
        self
    }

    /// The two ends of a bridge, where engineers wire it from: the middle of a cell past
    /// each end of its long side (`standoff` cells out: the first by default), clamped to
    /// the map. Engineers wire it from the end nearer their side's home.
    #[allow(clippy::cast_precision_loss)] // map sides are at most 1,536 cells
    pub fn bridge_ends(&self, bridge: DestructibleId) -> [Vec2; 2] {
        let a = self.destructible(bridge).area;
        let size = self.cell_size();
        let (w, h) = (self.terrain.width(), self.terrain.height());
        let mid = |lo: u32, hi: u32| (lo + hi + 1) as Scalar * 0.5 * size;
        if a.max.x - a.min.x >= a.max.y - a.min.y {
            let y = mid(a.min.y, a.max.y);
            let west = a.min.x.saturating_sub(self.standoff);
            let east = (a.max.x + self.standoff).min(w - 1);
            [
                Vec2 {
                    x: (west as Scalar + 0.5) * size,
                    y,
                },
                Vec2 {
                    x: (east as Scalar + 0.5) * size,
                    y,
                },
            ]
        } else {
            let x = mid(a.min.x, a.max.x);
            let north = a.min.y.saturating_sub(self.standoff);
            let south = (a.max.y + self.standoff).min(h - 1);
            [
                Vec2 {
                    x,
                    y: (north as Scalar + 0.5) * size,
                },
                Vec2 {
                    x,
                    y: (south as Scalar + 0.5) * size,
                },
            ]
        }
    }

    /// The end of `bridge` nearer `from`.
    pub fn bridge_end(&self, bridge: DestructibleId, from: Vec2) -> Vec2 {
        let [a, b] = self.bridge_ends(bridge);
        if (a - from).length() <= (b - from).length() {
            a
        } else {
            b
        }
    }

    /// How far `at` is from the rectangle of destructible `id`, m (0 on it).
    #[allow(clippy::cast_precision_loss)] // map sides are at most 1,536 cells
    pub fn distance_to(&self, id: DestructibleId, at: Vec2) -> Scalar {
        let a = self.destructible(id).area;
        let size = self.cell_size();
        let (x0, y0) = (a.min.x as Scalar * size, a.min.y as Scalar * size);
        let (x1, y1) = (
            (a.max.x + 1) as Scalar * size,
            (a.max.y + 1) as Scalar * size,
        );
        let dx = (x0 - at.x).max(0.0).max(at.x - x1);
        let dy = (y0 - at.y).max(0.0).max(at.y - y1);
        Vec2 { x: dx, y: dy }.length()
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

    /// The site `side` builds next on what it laid out from `from` to `to` (a line's ends, a
    /// fixed shape's corners), and the cell of it to build next: the piece nearest `from`
    /// that's still a site, at its first cell with nothing standing on it yet (for mines,
    /// which stand on no ground, its first cell not laid yet). None once all of it stands.
    pub fn next_to_build(
        &self,
        from: Cell,
        to: Cell,
        side: Side,
        content: &Content,
    ) -> Option<(StructureId, Cell)> {
        let (id, piece) = self
            .structures
            .iter()
            .filter(|(_, s)| {
                s.side == side
                    && matches!(s.state, StructureState::Site { .. })
                    && s.footprint.ends() == (from, to)
            })
            .min_by_key(|(_, s)| match s.footprint {
                Footprint::Line { first, .. } => first,
                Footprint::Rect(_) => 0,
            })?;
        let cells = piece.footprint.cells();
        let kind = content.structure(piece.def);
        let next = if kind.ground().is_some() {
            cells
                .iter()
                .copied()
                .find(|&c| !matches!(self.ground.get(c), Ground::Structure { .. }))
        } else {
            cells.get(piece.built(kind)).copied()
        };
        Some((id, next.or_else(|| cells.last().copied())?))
    }

    /// The kind of ground at `cell` without the structure standing there: what a structure
    /// built on it stands on (as `derive_ground` stamps the destructibles).
    pub fn bare_ground(&self, cell: Cell) -> GroundKind {
        let ground = *self.ground.get(cell);
        if !matches!(ground, Ground::Structure { .. }) {
            return ground.kind();
        }
        let under = self
            .destructibles
            .iter()
            .rev()
            .find(|d| structures::contains(d.area, cell));
        match under.map(|d| (d.kind, d.state)) {
            Some((DestructibleKind::Bridge, DestructibleState::Intact { .. })) => {
                GroundKind::Bridge
            }
            Some((DestructibleKind::Building { .. }, DestructibleState::Intact { .. })) => {
                GroundKind::Building
            }
            Some((DestructibleKind::Building { .. }, DestructibleState::Destroyed)) => {
                GroundKind::Rubble
            }
            Some((DestructibleKind::Bridge, DestructibleState::Destroyed)) | None => {
                Ground::Terrain(*self.terrain.get(cell)).kind()
            }
        }
    }

    /// The kind of ground at `pos`, or `None` outside the map.
    pub fn ground_kind_at(&self, pos: Vec2) -> Option<GroundKind> {
        self.cell_at(pos).map(|c| self.ground.get(c).kind())
    }

    /// The middle of what `footprint` stands on, m.
    pub fn footprint_center(&self, footprint: &Footprint) -> Vec2 {
        let b = footprint.bounds();
        self.cell_center(b.min).lerp(self.cell_center(b.max), 0.5)
    }

    /// The center of `cell`, m.
    #[allow(clippy::cast_precision_loss)] // map sides are at most 1,536 cells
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
            .filter(|(_, s)| !s.footprint.shared(&Footprint::Rect(area)).is_empty())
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
                let def = content.structure(s.def);
                def.ground().map(|kind| Stamp {
                    id,
                    cells: s.built_cells(def),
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
    fn a_bridge_has_an_end_past_each_end_of_its_long_side() {
        let def = crate::testing::TestMap::rows(&["..~~..", "..~~..", "......"])
            .bridge("B", crate::testing::rect(1, 1, 4, 1))
            .build();
        let map = Map::load(&def).unwrap();
        let b = map.destructible_named("B").unwrap();
        assert_eq!(map.bridge_ends(b), [vec2(1.0, 3.0), vec2(11.0, 3.0)]);
        assert_eq!(map.bridge_end(b, vec2(0.0, 0.0)), vec2(1.0, 3.0));
        assert_eq!(map.bridge_end(b, vec2(12.0, 0.0)), vec2(11.0, 3.0));
        assert!(map.distance_to(b, vec2(6.0, 3.0)).abs() < 1e-6);
        assert!((map.distance_to(b, vec2(6.0, 7.0)) - 3.0).abs() < 1e-6);
        assert_eq!(map.destructible_named("C"), None);
    }

    #[test]
    fn a_wiring_spot_clear_of_the_blast_is_one_free_cell_past_it() {
        let def = crate::testing::TestMap::rows(&["....~~....", "....~~....", ".........."])
            .bridge("B", crate::testing::rect(3, 1, 4, 1))
            .build();
        // A 2 m blast on 2 m cells touches the first cell past each end: the spot is
        // the middle of the third (cells 0 and 9).
        let map = Map::load(&def).unwrap().clear_of_blast(2.0);
        let b = map.destructible_named("B").unwrap();
        assert_eq!(map.bridge_ends(b), [vec2(1.0, 3.0), vec2(19.0, 3.0)]);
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
