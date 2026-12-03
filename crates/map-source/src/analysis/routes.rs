//! The editor's gameplay views: from each entry the walk to each sector's rally point (the
//! Routes overlay), and the cells a movement class can't enter (the Vehicles overlay).

use serde::Serialize;
use sim::content::MovementClassDef;
use sim::core::grid::{Cell, Grid};
use sim::map::Map;

use super::walk;
use crate::source::Point;

/// The walk on foot from an entry to a sector's rally point.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Route {
    pub entry: String,
    pub sector: String,
    /// Meters on foot.
    pub meters: f64,
    /// Cell centers where the way turns, from the entry.
    pub points: Vec<Point>,
}

/// Every entry's walk to every sector's rally point it can reach.
pub fn routes(map: &Map) -> Vec<Route> {
    let walkable = walk::on_foot(map);
    let ground = map.ground();
    let cell = f64::from(ground.cell_size());
    let mut out = Vec::new();
    for entry in &map.entries {
        let cost = walk::walk(&walkable, ground.cell_of(entry.at));
        for (id, sector) in map.sectors.iter() {
            let to = ground.cell_of(map.rally_point(id));
            let Some(meters) = walk::meters(cost[ground.index(to)], cell) else {
                continue;
            };
            let way = walk::trace(&walkable, &cost, to);
            out.push(Route {
                entry: entry.name.clone(),
                sector: sector.name.clone(),
                meters: meters.round(),
                points: turns(&way, cell),
            });
        }
    }
    out
}

/// The cells where a way changes direction (and its ends), as cell centers.
fn turns(way: &[Cell], cell: f64) -> Vec<Point> {
    let centre = |c: Cell| [(f64::from(c.x) + 0.5) * cell, (f64::from(c.y) + 0.5) * cell];
    let mut out: Vec<Point> = Vec::new();
    for (i, &c) in way.iter().enumerate() {
        let straight = i > 0 && i + 1 < way.len() && {
            let (a, b) = (way[i - 1], way[i + 1]);
            i64::from(c.x) - i64::from(a.x) == i64::from(b.x) - i64::from(c.x)
                && i64::from(c.y) - i64::from(a.y) == i64::from(b.y) - i64::from(c.y)
        };
        if !straight {
            out.push(centre(c));
        }
    }
    out
}

/// The cells `class` can't enter, as runs along each row: `[x, y, length]`.
pub fn blocked(map: &Map, class: &MovementClassDef) -> Vec<[u32; 3]> {
    runs(&walk::passable(map, class), false)
}

/// Runs of `value` along each row: `[x, y, length]`.
pub fn runs(grid: &Grid<bool>, value: bool) -> Vec<[u32; 3]> {
    let mut out = Vec::new();
    for y in 0..grid.height() {
        let mut start: Option<u32> = None;
        for x in 0..=grid.width() {
            let on = x < grid.width() && *grid.get(Cell { x, y }) == value;
            match (on, start) {
                (true, None) => start = Some(x),
                (false, Some(s)) => {
                    out.push([s, y, x - s]);
                    start = None;
                }
                _ => {}
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::shipped;

    fn small() -> Map {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/maps/small.map.json");
        let source = crate::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        Map::load(&crate::compile(&source, &shipped()).unwrap().def).unwrap()
    }

    #[test]
    fn the_entry_walks_to_every_rally_point_over_the_bridge() {
        let routes = routes(&small());
        let sectors: Vec<&str> = routes.iter().map(|r| r.sector.as_str()).collect();
        assert_eq!(sectors, ["West", "East"]);
        let west = &routes[0];
        assert_eq!(west.entry, "East road");
        assert!(west.meters > 60.0, "{}", west.meters);
        assert!(west.points.len() >= 2);
        // The way crosses the river only where the bridge is (x 32 to 50, y 20 to 26).
        for pair in west.points.windows(2) {
            let mid = [
                f64::midpoint(pair[0][0], pair[1][0]),
                f64::midpoint(pair[0][1], pair[1][1]),
            ];
            assert!(
                !(36.0..44.0).contains(&mid[0]) || (20.0..=26.0).contains(&mid[1]),
                "{pair:?}"
            );
        }
    }

    #[test]
    fn vehicles_cant_enter_the_river_or_buildings() {
        let map = small();
        let style = shipped();
        let vehicle = style.movement.iter().find(|c| c.id == "vehicle").unwrap();
        let runs = blocked(&map, vehicle);
        let count: u32 = runs.iter().map(|r| r[2]).sum();
        assert!(count > 40, "{count}");
        // A house's cell (b1 at 10, 10, 6 × 6 m: cells 5 to 7) is blocked.
        assert!(
            runs.iter()
                .any(|r| r[1] == 6 && r[0] <= 5 && r[0] + r[2] > 5)
        );
    }
}
