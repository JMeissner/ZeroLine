//! How the roads connect, and where the water can be crossed: by the cells each feature
//! covers in the compiled grid, so it agrees with what the simulation sees.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use map_source::curve::flatten;
use map_source::raster::{cells_inside, cells_near};
use map_source::source::{MapSource, Point};
use map_source::style::MapStyle;
use sim::core::grid::Cell;
use sim::map::{DestructibleDef, MapDef, Terrain};

use super::{at, who};

type Cells = BTreeSet<(u32, u32)>;

pub fn write(out: &mut String, s: &MapSource, style: &MapStyle, def: &MapDef) {
    roads(out, s, style, def);
    water(out, s, style, def);
}

fn set(cells: Vec<Cell>) -> Cells {
    cells.into_iter().map(|c| (c.x, c.y)).collect()
}

/// The middle of a set of cells, in meters.
#[allow(clippy::cast_precision_loss)] // a few thousand cells
fn centre(cells: &Cells, cell: f64) -> Point {
    let n = cells.len().max(1) as f64;
    let (x, y) = cells.iter().fold((0.0, 0.0), |(x, y), &(cx, cy)| {
        (x + f64::from(cx) + 0.5, y + f64::from(cy) + 0.5)
    });
    [x / n * cell, y / n * cell]
}

/// A road as the grid has it.
struct Road {
    name: String,
    line: Vec<Point>,
    cells: Cells,
}

/// Which roads meet, and where: per road, what it meets; and the roads in groups that
/// connect (by road or bridge), by the index of each group's first road.
struct Links {
    meets: Vec<Vec<String>>,
    /// Per road, the bridges at its ends and the roads on their far side.
    over: Vec<Vec<String>>,
    group: Vec<usize>,
}

impl Links {
    fn join(&mut self, i: usize, j: usize) {
        let (gi, gj) = (root(&mut self.group, i), root(&mut self.group, j));
        self.group[gi.max(gj)] = gi.min(gj);
    }
}

/// Which roads meet, where each reaches the map's edge, and the separate networks.
fn roads(out: &mut String, s: &MapSource, style: &MapStyle, def: &MapDef) {
    let cell = f64::from(def.cell_size);
    let roads: Vec<Road> = s
        .roads
        .iter()
        .filter_map(|r| {
            let class = style.roads.classes.get(&r.class)?;
            let line = flatten(r.path(), false);
            // Even a path narrower than a cell gets the cells it runs through.
            let half = (style.roads.width(class, r.lanes, r.width) / 2.0).max(cell * 0.75);
            let cells = set(cells_near(&line, half, cell, def.width, def.height));
            let name = if r.name.is_empty() { &r.id } else { &r.name };
            Some(Road {
                name: name.clone(),
                line,
                cells,
            })
        })
        .collect();
    if roads.is_empty() {
        return;
    }
    let links = links(&roads, def);
    let _ = write!(
        out,
        "
road network
"
    );
    let size = [f64::from(def.width) * cell, f64::from(def.height) * cell];
    for ((road, meets), over) in roads.iter().zip(&links.meets).zip(&links.over) {
        let mut parts: Vec<String> = Vec::new();
        if !meets.is_empty() {
            parts.push(format!("meets {}", meets.join(", ")));
        }
        parts.extend(over.iter().cloned());
        let edges: Vec<String> = [road.line.first(), road.line.last()]
            .into_iter()
            .flatten()
            .filter(|p| on_edge(**p, size, cell))
            .map(|p| at(*p))
            .collect();
        if !edges.is_empty() {
            parts.push(format!("leaves the map at {}", edges.join(", ")));
        }
        if parts.is_empty() {
            parts.push("meets no other road".to_owned());
        }
        let _ = writeln!(out, "  {}: {}", road.name, parts.join("; "));
    }
    let networks = networks(&roads, links);
    if networks.len() == 1 {
        if roads.len() > 1 {
            let _ = writeln!(out, "  every road connects to every other");
        }
    } else {
        let list: Vec<String> = networks
            .iter()
            .map(|n| format!("[{}]", n.join(", ")))
            .collect();
        let _ = writeln!(
            out,
            "  {} separate networks: {}",
            networks.len(),
            list.join(" ")
        );
    }
}

/// Roads that share a cell meet there; a bridge joins the roads that reach it (a road
/// stops at the water's edge).
fn links(roads: &[Road], def: &MapDef) -> Links {
    let cell = f64::from(def.cell_size);
    let mut links = Links {
        meets: vec![Vec::new(); roads.len()],
        over: vec![Vec::new(); roads.len()],
        group: (0..roads.len()).collect(),
    };
    for (i, a) in roads.iter().enumerate() {
        for (j, b) in roads.iter().enumerate().skip(i + 1) {
            let shared: Cells = a.cells.intersection(&b.cells).copied().collect();
            if shared.is_empty() {
                continue;
            }
            let spot = at(centre(&shared, cell));
            links.meets[i].push(format!("{} at {spot}", b.name));
            links.meets[j].push(format!("{} at {spot}", a.name));
            links.join(i, j);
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
            let others: Vec<&str> = ends
                .iter()
                .filter(|&&j| j != i)
                .map(|&j| roads[j].name.as_str())
                .collect();
            links.over[i].push(if others.is_empty() {
                format!("over {name}")
            } else {
                format!("over {name} to {}", others.join(", "))
            });
            links.join(i, ends[0]);
        }
    }
    links
}

/// The roads' names in connected groups, in road order.
fn networks(roads: &[Road], mut links: Links) -> Vec<Vec<&str>> {
    let mut groups: BTreeMap<usize, Vec<&str>> = BTreeMap::new();
    for (i, road) in roads.iter().enumerate() {
        let g = root(&mut links.group, i);
        groups.entry(g).or_default().push(&road.name);
    }
    groups.into_values().collect()
}

fn root(group: &mut [usize], mut i: usize) -> usize {
    while group[i] != i {
        group[i] = group[group[i]];
        i = group[i];
    }
    i
}

fn on_edge(p: Point, size: [f64; 2], cell: f64) -> bool {
    p[0] <= cell || p[1] <= cell || p[0] >= size[0] - cell || p[1] >= size[1] - cell
}

/// For each water feature: the bridges over it and the fords in it or beside it.
fn water(out: &mut String, s: &MapSource, style: &MapStyle, def: &MapDef) {
    let cell = f64::from(def.cell_size);
    let (w, h) = (def.width, def.height);
    // (who, kind, terrain, cells)
    let mut features: Vec<(String, &str, Terrain, Cells)> = Vec::new();
    for a in &s.areas {
        if let Some(kind) = style.areas.get(&a.kind)
            && matches!(kind.terrain, Terrain::Water | Terrain::Ford)
        {
            let cells = set(cells_inside(&flatten(a.path(), true), cell, w, h));
            features.push((who(&a.id, &a.name), &a.kind, kind.terrain, cells));
        }
    }
    for l in &s.lines {
        if let Some(kind) = style.lines.get(&l.kind)
            && matches!(kind.terrain, Terrain::Water | Terrain::Ford)
        {
            let line = flatten(l.path(), false);
            let cells = set(cells_near(&line, l.width / 2.0, cell, w, h));
            features.push((who(&l.id, &l.name), &l.kind, kind.terrain, cells));
        }
    }
    if features.is_empty() {
        return;
    }
    let fords = ford_patches(def);
    let _ = write!(out, "\nwater crossings\n");
    for (name, kind, terrain, cells) in &features {
        if *terrain == Terrain::Ford {
            let _ = writeln!(out, "  {name} ({kind}): fordable all along");
            continue;
        }
        let bridges: Vec<&str> = def
            .destructibles
            .iter()
            .filter(|d| matches!(d, DestructibleDef::Bridge { .. }))
            .filter(|d| {
                let a = d.area();
                (a.x..a.x + a.width).any(|x| (a.y..a.y + a.height).any(|y| cells.contains(&(x, y))))
            })
            .map(DestructibleDef::name)
            .collect();
        let near = |&(x, y): &(u32, u32)| {
            [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .any(|&(dx, dy)| {
                    let (nx, ny) = (x.checked_add_signed(dx), y.checked_add_signed(dy));
                    matches!((nx, ny), (Some(nx), Some(ny)) if cells.contains(&(nx, ny)))
                })
        };
        let fords: Vec<String> = fords
            .iter()
            .filter(|patch| patch.iter().any(near))
            .map(|patch| {
                format!(
                    "ford at {} ({} cells)",
                    at(centre(patch, cell)),
                    patch.len()
                )
            })
            .collect();
        let mut crossings: Vec<String> = Vec::new();
        if !bridges.is_empty() {
            crossings.push(format!("bridges {}", bridges.join(", ")));
        }
        crossings.extend(fords);
        let crossings = if crossings.is_empty() {
            "no crossing".to_owned()
        } else {
            crossings.join("; ")
        };
        let _ = writeln!(out, "  {name} ({kind}): {crossings}");
    }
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
