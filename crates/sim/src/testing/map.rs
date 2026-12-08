//! `TestMap`: builds a `MapDef` from rows of symbols.

use crate::core::math::{Scalar, Vec2, vec2};
use crate::map::{
    AirEntryDef, CellArea, DestructibleDef, EntryDef, LegendEntry, MapDef, RallyPointDef,
    SectorDef, StagingPointDef, Terrain,
};
use crate::testing::rect;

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
/// center of the first cell that isn't water. Without `rally`, sector A's rally point is the
/// dry cell of A nearest the middle of the map's west edge (where M5's default defender rally
/// point was), and any other sector's the dry cell nearest its centroid; "dry" is open, road,
/// forest or hill, not under a destructible. No staging points unless `staging` adds some.
#[derive(Clone)]
pub struct TestMap {
    cell_size: Scalar,
    terrain: Vec<String>,
    sectors: Option<Vec<String>>,
    destructibles: Vec<DestructibleDef>,
    entries: Vec<EntryDef>,
    /// `(sector key, at)`.
    rally: Vec<(char, Vec2)>,
    staging: Vec<StagingPointDef>,
    air_entries: Vec<AirEntryDef>,
}

impl TestMap {
    pub fn rows(rows: &[&str]) -> TestMap {
        TestMap {
            cell_size: 2.0,
            terrain: rows.iter().map(|r| (*r).to_owned()).collect(),
            sectors: None,
            destructibles: Vec::new(),
            entries: Vec::new(),
            rally: Vec::new(),
            staging: Vec::new(),
            air_entries: Vec::new(),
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

    /// The last bridge's or building's hit points (100 unless set).
    pub fn hp(mut self, hp: Scalar) -> TestMap {
        match self.destructibles.last_mut() {
            Some(
                DestructibleDef::Bridge { hp: h, .. } | DestructibleDef::Building { hp: h, .. },
            ) => {
                *h = hp;
            }
            None => panic!("hp before any bridge or building"),
        }
        self
    }

    pub fn entry(mut self, name: &str, at: Vec2) -> TestMap {
        self.entries.push(EntryDef {
            name: name.into(),
            at,
        });
        self
    }

    /// Sector `key`'s rally point.
    pub fn rally(mut self, key: char, at: Vec2) -> TestMap {
        self.rally.push((key, at));
        self
    }

    /// An air entry named `name` at `at`.
    pub fn air_entry(mut self, name: &str, at: Vec2) -> TestMap {
        self.air_entries.push(AirEntryDef {
            name: name.into(),
            at,
        });
        self
    }

    /// A staging point at `at` (it belongs to the sector it lies in), named after `key`.
    pub fn staging(mut self, key: char, at: Vec2) -> TestMap {
        self.staging.push(StagingPointDef {
            name: format!("Staging {key}"),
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
            .clone()
            .unwrap_or_else(|| vec!["A".repeat(width as usize); height as usize]);
        let mut keys: Vec<char> = Vec::new();
        for c in sector_grid.iter().flat_map(|r| r.chars()) {
            if !keys.contains(&c) {
                keys.push(c);
            }
        }
        let rally_points = keys
            .iter()
            .map(|&k| RallyPointDef {
                name: format!("Rally {k}"),
                at: self.rally.iter().find(|(key, _)| *key == k).map_or_else(
                    || self.default_rally(k, keys[0] == k, &sector_grid),
                    |&(_, at)| at,
                ),
            })
            .collect();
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
            rally_points,
            staging_points: self.staging,
            air_entries: self.air_entries,
        }
    }

    /// The dry cell of sector `key` nearest the west edge's middle (the first sector) or the
    /// sector's centroid (the others), at its center.
    #[allow(clippy::cast_precision_loss)] // test maps are tiny
    fn default_rally(&self, key: char, first: bool, sector_grid: &[String]) -> Vec2 {
        let cells: Vec<(usize, usize)> = sector_grid
            .iter()
            .enumerate()
            .flat_map(|(y, row)| {
                row.chars()
                    .enumerate()
                    .filter(move |&(_, c)| c == key)
                    .map(move |(x, _)| (x, y))
            })
            .collect();
        let center = |(x, y): (usize, usize)| {
            vec2(
                (x as Scalar + 0.5) * self.cell_size,
                (y as Scalar + 0.5) * self.cell_size,
            )
        };
        let target = if first {
            let height = self.terrain.len() as Scalar * self.cell_size;
            vec2(1.0, height / 2.0)
        } else {
            let sum = cells.iter().fold(vec2(0.0, 0.0), |s, &c| s + center(c));
            sum / cells.len().max(1) as Scalar
        };
        let dry = |&(x, y): &(usize, usize)| {
            let terrain = self.terrain[y].chars().nth(x).unwrap_or('~');
            let covered = self.destructibles.iter().any(|d| {
                let a = d.area();
                (a.x as usize..(a.x + a.width) as usize).contains(&x)
                    && (a.y as usize..(a.y + a.height) as usize).contains(&y)
            });
            matches!(terrain, '.' | '=' | 'T' | '^') && !covered
        };
        cells
            .iter()
            .filter(|c| dry(c))
            .map(|&c| center(c))
            .min_by(|a, b| {
                (*a - target)
                    .length_squared()
                    .total_cmp(&(*b - target).length_squared())
            })
            .unwrap_or(target)
    }
}

/// The two-axis map (plan M8, scenario tests): 360 × 400 m, a river north–south at
/// x = 196–204 m with a bridge in the north (*North bridge*, y = 46–54 m) and one in the
/// south (*South bridge*, y = 346–354 m): 300 m apart, beyond the reach of any weapon, so a
/// line at one can't help the other. Sectors: *Rear* (`R`, x < 100 m), *West north* (`N`,
/// y < 200 m) and *West south* (`S`) between it and the river, *East north* (`E`) and
/// *East south* (`F`) beyond; the attacker holds `E` and `F`, with staging points 120 m
/// from the river at (324, 50) and (324, 350) m. One entry on the east edge between them,
/// (358, 200) m. `south` gives the south crossing's terrain: `'='` a bridge over the river,
/// `'f'` a ford instead.
pub fn two_axis(south: char) -> TestMap {
    let rows: Vec<String> = (0..200)
        .map(|y| {
            (0..180)
                .map(|x| {
                    let river = (98..102).contains(&x);
                    let ford = south == 'f' && (173..177).contains(&y);
                    if river && ford {
                        'f'
                    } else if river {
                        '~'
                    } else {
                        '.'
                    }
                })
                .collect()
        })
        .collect();
    let sectors: Vec<String> = (0..200)
        .map(|y| {
            (0..180)
                .map(|x| match (x, y < 100) {
                    (0..50, _) => 'R',
                    (50..100, true) => 'N',
                    (50..100, false) => 'S',
                    (_, true) => 'E',
                    (_, false) => 'F',
                })
                .collect()
        })
        .collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let sectors: Vec<&str> = sectors.iter().map(String::as_str).collect();
    let map = TestMap::rows(&rows)
        .sectors(&sectors)
        .bridge("North bridge", rect(96, 23, 8, 4))
        .entry("East", vec2(358.0, 200.0))
        .staging('E', vec2(324.0, 50.0))
        .staging('F', vec2(324.0, 350.0));
    if south == 'f' {
        map
    } else {
        map.bridge("South bridge", rect(96, 173, 8, 4))
    }
}
