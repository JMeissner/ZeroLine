//! How the roads connect, and where the water can be crossed, in words. The analyses are
//! `map_source::analysis::network`'s, which the map's lint shares.

use std::fmt::Write;

use map_source::analysis::network::{self, WaterBody};
use map_source::source::{MapSource, Point};
use map_source::style::MapStyle;
use sim::map::{MapDef, Terrain};

use super::{at, who};

pub fn write(out: &mut String, s: &MapSource, style: &MapStyle, def: &MapDef) {
    roads(out, s, style, def);
    water(out, &network::water(s, style, def));
}

/// Which roads meet, where each reaches the map's edge, and the separate networks.
fn roads(out: &mut String, s: &MapSource, style: &MapStyle, def: &MapDef) {
    let cell = f64::from(def.cell_size);
    let roads = network::grid_roads(s, style, def);
    if roads.is_empty() {
        return;
    }
    let links = network::links(&roads, def);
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
            let list: Vec<String> = meets
                .iter()
                .map(|(name, spot)| format!("{name} at {}", at(*spot)))
                .collect();
            parts.push(format!("meets {}", list.join(", ")));
        }
        parts.extend(over.iter().map(|(name, others)| {
            if others.is_empty() {
                format!("over {name}")
            } else {
                format!("over {name} to {}", others.join(", "))
            }
        }));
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
    if links.networks.len() == 1 {
        if roads.len() > 1 {
            let _ = writeln!(out, "  every road connects to every other");
        }
    } else {
        let list: Vec<String> = links
            .networks
            .iter()
            .map(|n| format!("[{}]", n.join(", ")))
            .collect();
        let _ = writeln!(
            out,
            "  {} separate networks: {}",
            links.networks.len(),
            list.join(" ")
        );
    }
}

fn on_edge(p: Point, size: [f64; 2], cell: f64) -> bool {
    p[0] <= cell || p[1] <= cell || p[0] >= size[0] - cell || p[1] >= size[1] - cell
}

/// For each water feature: the bridges over it and the fords in it or beside it.
fn water(out: &mut String, bodies: &[WaterBody]) {
    if bodies.is_empty() {
        return;
    }
    let _ = write!(out, "\nwater crossings\n");
    for b in bodies {
        let name = who(&b.id, &b.name);
        if b.terrain == Terrain::Ford {
            let _ = writeln!(out, "  {name} ({}): fordable all along", b.kind);
            continue;
        }
        let mut crossings: Vec<String> = Vec::new();
        if !b.bridges.is_empty() {
            crossings.push(format!("bridges {}", b.bridges.join(", ")));
        }
        crossings.extend(
            b.fords
                .iter()
                .map(|(middle, n)| format!("ford at {} ({n} cells)", at(*middle))),
        );
        let crossings = if crossings.is_empty() {
            "no crossing".to_owned()
        } else {
            crossings.join("; ")
        };
        let _ = writeln!(out, "  {name} ({}): {crossings}", b.kind);
    }
}
