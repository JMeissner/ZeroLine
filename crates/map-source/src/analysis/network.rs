//! How the roads connect, and where the water can be crossed: by the cells each feature
//! covers in the compiled grid, so it agrees with what the simulation sees.

use std::collections::{BTreeMap, BTreeSet};

use sim::core::grid::Cell;
use sim::map::{DestructibleDef, MapDef, Terrain};

use crate::curve::flatten;
use crate::raster::{cells_inside, cells_near};
use crate::source::{MapSource, Point};
use crate::style::MapStyle;

pub type Cells = BTreeSet<(u32, u32)>;

fn set(cells: Vec<Cell>) -> Cells {
    cells.into_iter().map(|c| (c.x, c.y)).collect()
}

/// The middle of a set of cells, in meters.
#[allow(clippy::cast_precision_loss)] // a few thousand cells
pub fn centre(cells: &Cells, cell: f64) -> Point {
    let n = cells.len().max(1) as f64;
    let (x, y) = cells.iter().fold((0.0, 0.0), |(x, y), &(cx, cy)| {
        (x + f64::from(cx) + 0.5, y + f64::from(cy) + 0.5)
    });
    [x / n * cell, y / n * cell]
}

/// A road as the grid has it: its name (its id when it has none), line and cells.
pub struct GridRoad {
    pub name: String,
    pub line: Vec<Point>,
    pub cells: Cells,
}

/// Which roads meet, and where.
pub struct Links {
    /// Per road: `(the other road, where they meet)`.
    pub meets: Vec<Vec<(String, Point)>>,
    /// Per road: the bridges it reaches, each with the roads on its far side.
    pub over: Vec<Vec<(String, Vec<String>)>>,
    /// The roads in groups that connect (by road or bridge), in road order.
    pub networks: Vec<Vec<String>>,
}

/// The roads that have a class, as the grid has them.
pub fn grid_roads(s: &MapSource, style: &MapStyle, def: &MapDef) -> Vec<GridRoad> {
    let cell = f64::from(def.cell_size);
    s.roads
        .iter()
        .filter_map(|r| {
            let class = style.roads.classes.get(&r.class)?;
            let line = flatten(r.path(), false);
            // Even a path narrower than a cell gets the cells it runs through.
            let half = (style.roads.width(class, r.lanes, r.width) / 2.0).max(cell * 0.75);
            let cells = set(cells_near(&line, half, cell, def.width, def.height));
            let name = if r.name.is_empty() { &r.id } else { &r.name };
            Some(GridRoad {
                name: name.clone(),
                line,
                cells,
            })
        })
        .collect()
}

/// Roads that share a cell meet there; a bridge joins the roads that reach it.
pub fn links(roads: &[GridRoad], def: &MapDef) -> Links {
    let cell = f64::from(def.cell_size);
    let mut meets = vec![Vec::new(); roads.len()];
    let mut over = vec![Vec::new(); roads.len()];
    let mut group: Vec<usize> = (0..roads.len()).collect();
    let join = |group: &mut Vec<usize>, i: usize, j: usize| {
        let (gi, gj) = (root(group, i), root(group, j));
        group[gi.max(gj)] = gi.min(gj);
    };
    for (i, a) in roads.iter().enumerate() {
        for (j, b) in roads.iter().enumerate().skip(i + 1) {
            let shared: Cells = a.cells.intersection(&b.cells).copied().collect();
            if shared.is_empty() {
                continue;
            }
            let spot = centre(&shared, cell);
            meets[i].push((b.name.clone(), spot));
            meets[j].push((a.name.clone(), spot));
            join(&mut group, i, j);
        }
    }
    for d in &def.destructibles {
        let DestructibleDef::Bridge { name, area, .. } = d else {
            continue;
        };
        let reach = |&(x, y): &(u32, u32)| {
            x + 1 >= area.x
                && x <= area.x + area.width
                && y + 1 >= area.y
                && y <= area.y + area.height
        };
        let ends: Vec<usize> = (0..roads.len())
            .filter(|&i| roads[i].cells.iter().any(reach))
            .collect();
        for &i in &ends {
            let others = ends
                .iter()
                .filter(|&&j| j != i)
                .map(|&j| roads[j].name.clone())
                .collect();
            over[i].push((name.clone(), others));
            join(&mut group, i, ends[0]);
        }
    }
    let mut groups: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for (i, road) in roads.iter().enumerate() {
        let g = root(&mut group, i);
        groups.entry(g).or_default().push(road.name.clone());
    }
    Links {
        meets,
        over,
        networks: groups.into_values().collect(),
    }
}

fn root(group: &mut [usize], mut i: usize) -> usize {
    while group[i] != i {
        group[i] = group[group[i]];
        i = group[i];
    }
    i
}

/// A body of water: an area or a line whose kind makes water or ford.
pub struct WaterBody {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub terrain: Terrain,
    pub cells: Cells,
    /// The bridges over it.
    pub bridges: Vec<String>,
    /// The ford patches in it or beside it: their middle and size in cells.
    pub fords: Vec<(Point, usize)>,
}

/// Every water feature with the bridges over it and the fords in or beside it.
pub fn water(s: &MapSource, style: &MapStyle, def: &MapDef) -> Vec<WaterBody> {
    let cell = f64::from(def.cell_size);
    let (w, h) = (def.width, def.height);
    let mut bodies: Vec<WaterBody> = Vec::new();
    let mut add = |id: &str, name: &str, kind: &str, terrain: Terrain, cells: Cells| {
        bodies.push(WaterBody {
            id: id.to_owned(),
            name: name.to_owned(),
            kind: kind.to_owned(),
            terrain,
            cells,
            bridges: Vec::new(),
            fords: Vec::new(),
        });
    };
    for a in &s.areas {
        if let Some(kind) = style.areas.get(&a.kind)
            && matches!(kind.terrain, Terrain::Water | Terrain::Ford)
        {
            let cells = set(cells_inside(&flatten(a.path(), true), cell, w, h));
            add(&a.id, &a.name, &a.kind, kind.terrain, cells);
        }
    }
    for l in &s.lines {
        if let Some(kind) = style.lines.get(&l.kind)
            && matches!(kind.terrain, Terrain::Water | Terrain::Ford)
        {
            let line = flatten(l.path(), false);
            let cells = set(cells_near(&line, l.width / 2.0, cell, w, h));
            add(&l.id, &l.name, &l.kind, kind.terrain, cells);
        }
    }
    let fords = ford_patches(def);
    for b in &mut bodies {
        let cells = &b.cells;
        b.bridges = def
            .destructibles
            .iter()
            .filter(|d| matches!(d, DestructibleDef::Bridge { .. }))
            .filter(|d| {
                let a = d.area();
                (a.x..a.x + a.width).any(|x| (a.y..a.y + a.height).any(|y| cells.contains(&(x, y))))
            })
            .map(|d| d.name().to_owned())
            .collect();
        let near = |&(x, y): &(u32, u32)| {
            [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .any(|&(dx, dy)| {
                    let (nx, ny) = (x.checked_add_signed(dx), y.checked_add_signed(dy));
                    matches!((nx, ny), (Some(nx), Some(ny)) if cells.contains(&(nx, ny)))
                })
        };
        b.fords = fords
            .iter()
            .filter(|patch| patch.iter().any(near))
            .map(|patch| (centre(patch, cell), patch.len()))
            .collect();
    }
    bodies
}

/// The ford cells of the grid, in edge-connected patches.
fn ford_patches(def: &MapDef) -> Vec<Cells> {
    let ford: Vec<char> = def
        .legend
        .iter()
        .filter(|l| l.terrain == Terrain::Ford)
        .filter_map(|l| l.symbol.chars().next())
        .collect();
    let mut left: Cells = Cells::new();
    for (y, row) in (0u32..).zip(&def.terrain) {
        for (x, c) in (0u32..).zip(row.chars()) {
            if ford.contains(&c) {
                left.insert((x, y));
            }
        }
    }
    let mut patches = Vec::new();
    while let Some(&first) = left.iter().next() {
        left.remove(&first);
        let mut patch = Cells::from([first]);
        let mut todo = vec![first];
        while let Some((x, y)) = todo.pop() {
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (Some(nx), Some(ny)) = (x.checked_add_signed(dx), y.checked_add_signed(dy))
                else {
                    continue;
                };
                if left.remove(&(nx, ny)) {
                    patch.insert((nx, ny));
                    todo.push((nx, ny));
                }
            }
        }
        patches.push(patch);
    }
    patches
}
