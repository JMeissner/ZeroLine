//! `TestMap`: builds a `MapDef` from rows of symbols.

use crate::core::math::{Scalar, Vec2, vec2};
use crate::map::{CellArea, DestructibleDef, EntryDef, LegendEntry, MapDef, SectorDef, Terrain};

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
