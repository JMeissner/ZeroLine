//! Gameplay warnings about a map that builds: water nothing crosses, roads in separate
//! pieces, sectors without cover, entries a short walk from another sector's rally point, and
//! sectors no vehicle can reach, and air entries away from the map's edge. The thresholds are `lint` in `content/map-style.json`, set
//! from River town, the reference map, which comes out clean.

use serde::Deserialize;
use sim::map::{Ground, Map, MapDef, Terrain};

use super::network;
use super::walk;
use crate::problem::{FeatureRef, Place, Problem, meters};
use crate::source::MapSource;
use crate::style::MapStyle;

/// `lint` in `content/map-style.json`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LintRules {
    /// A sector's least share of cover (forest, hill and buildings), 0 to 1.
    pub sector_cover: f64,
    /// The shortest walk from an entry to another sector's rally point (m).
    pub entry_to_rally: f64,
    /// A mission's shortest walk from an entry to its deployment area (m).
    pub entry_to_deploy: f64,
    /// The movement class (`content/movement.json`) every sector must be reachable by.
    pub vehicle_class: String,
}

/// The warnings about a map that loaded.
pub fn lint(source: &MapSource, style: &MapStyle, def: &MapDef, map: &Map) -> Vec<Problem> {
    let mut out = Vec::new();
    water(source, style, def, &mut out);
    roads(source, style, def, &mut out);
    cover(source, style, map, &mut out);
    entries(source, style, map, &mut out);
    vehicles(source, style, map, &mut out);
    air_entries(source, map, &mut out);
    out
}

/// An air entry more than a cell from every edge of the map (plan M15, Decision 7): a
/// plane would appear out of nowhere.
fn air_entries(source: &MapSource, map: &Map, out: &mut Vec<Problem>) {
    let bounds = map.bounds();
    let cell = map.cell_size();
    for p in source
        .points
        .iter()
        .filter(|p| p.kind == crate::source::PointKind::AirEntry)
    {
        #[allow(clippy::cast_possible_truncation)] // positions are a few hundred meters
        let (x, y) = (p.at[0] as f32, p.at[1] as f32);
        let edge = x.min(y).min(bounds.width - x).min(bounds.height - y);
        if edge > cell {
            out.push(
                Problem::warning(
                    Place::Points,
                    format!("is {edge:.0} m from the map's edge; an air entry belongs on it"),
                )
                .about(FeatureRef::new(&p.id, &p.name)),
            );
        }
    }
}

fn water(source: &MapSource, style: &MapStyle, def: &MapDef, out: &mut Vec<Problem>) {
    for b in network::water(source, style, def) {
        if b.terrain != Terrain::Water || !b.bridges.is_empty() || !b.fords.is_empty() {
            continue;
        }
        let place = if source.lines.iter().any(|l| l.id == b.id) {
            Place::Lines
        } else {
            Place::Areas
        };
        out.push(
            Problem::warning(
                place,
                "has no bridge or ford: nothing crosses it (draw a road across, or a ford)",
            )
            .about(FeatureRef::new(&b.id, &b.name)),
        );
    }
}

fn roads(source: &MapSource, style: &MapStyle, def: &MapDef, out: &mut Vec<Problem>) {
    let roads = network::grid_roads(source, style, def);
    let networks = network::links(&roads, def).networks;
    if networks.len() > 1 {
        let list: Vec<String> = networks
            .iter()
            .map(|n| format!("[{}]", n.join(", ")))
            .collect();
        out.push(Problem::warning(
            Place::Roads,
            format!(
                "form {} separate networks: {}; join them, or bridge the water between",
                networks.len(),
                list.join(" ")
            ),
        ));
    }
}

/// The sector's feature, for a problem about it.
fn sector_ref(source: &MapSource, name: &str) -> FeatureRef {
    source.sectors.iter().find(|s| s.name == name).map_or_else(
        || FeatureRef::new("", name),
        |s| FeatureRef::new(&s.id, &s.name),
    )
}

#[allow(clippy::cast_precision_loss)] // cell counts are small
fn cover(source: &MapSource, style: &MapStyle, map: &Map, out: &mut Vec<Problem>) {
    let grid = map.sectors.grid();
    let ground = map.ground();
    let mut counts = vec![(0u32, 0u32); map.sectors.len()];
    for (i, g) in ground.as_slice().iter().enumerate() {
        let s = grid.get(grid.cell_at(i)).index();
        counts[s].0 += 1;
        let covered = matches!(
            g,
            Ground::Terrain(Terrain::Forest | Terrain::Hill) | Ground::Building(_)
        );
        if covered {
            counts[s].1 += 1;
        }
    }
    let least = style.lint.sector_cover;
    for (id, sector) in map.sectors.iter() {
        let (all, covered) = counts[id.index()];
        let share = f64::from(covered) / f64::from(all.max(1));
        if share < least {
            out.push(
                Problem::warning(
                    Place::Sectors,
                    format!(
                        "has {:.1}% cover (forest, hill, buildings); under {:.1}% a defender has nowhere to stand",
                        share * 100.0,
                        least * 100.0
                    ),
                )
                .about(sector_ref(source, &sector.name)),
            );
        }
    }
}

fn entries(source: &MapSource, style: &MapStyle, map: &Map, out: &mut Vec<Problem>) {
    let walkable = walk::on_foot(map);
    let ground = map.ground();
    let cell = f64::from(ground.cell_size());
    for entry in &map.entries {
        let cost = walk::walk(&walkable, ground.cell_of(entry.at));
        let own = map.sectors.sector_at(entry.at);
        for (id, sector) in map.sectors.iter() {
            if id == own {
                continue;
            }
            let at = map.rally_point(id);
            let Some(m) = walk::meters(cost[ground.index(ground.cell_of(at))], cell) else {
                continue;
            };
            if m < style.lint.entry_to_rally {
                let me = source
                    .points
                    .iter()
                    .find(|p| p.name == entry.name)
                    .map_or_else(
                        || FeatureRef::new("", &entry.name),
                        |p| FeatureRef::new(&p.id, &p.name),
                    );
                out.push(
                    Problem::warning(
                        Place::Points,
                        format!(
                            "is {m:.0} m on foot from {}'s rally point; under {} m an attack is there before the defense",
                            sector.name, style.lint.entry_to_rally
                        ),
                    )
                    .about(me)
                    .at([f64::from(at.x), f64::from(at.y)]),
                );
            }
        }
    }
}

fn vehicles(source: &MapSource, style: &MapStyle, map: &Map, out: &mut Vec<Problem>) {
    let Some(class) = style
        .movement
        .iter()
        .find(|c| c.id == style.lint.vehicle_class)
    else {
        return;
    };
    let passable = walk::passable(map, class);
    let ground = map.ground();
    let mut reached = vec![false; ground.len()];
    for entry in &map.entries {
        for (i, c) in walk::walk(&passable, ground.cell_of(entry.at))
            .iter()
            .enumerate()
        {
            reached[i] |= *c != u64::MAX;
        }
    }
    let grid = map.sectors.grid();
    for (id, sector) in map.sectors.iter() {
        let any = (0..grid.len()).any(|i| reached[i] && *grid.get(grid.cell_at(i)) == id);
        if !any {
            let rally = map.rally_point(id);
            out.push(
                Problem::warning(
                    Place::Sectors,
                    format!(
                        "no {} can reach it from an entry (rally point at {})",
                        class.name.to_lowercase(),
                        meters([f64::from(rally.x), f64::from(rally.y)])
                    ),
                )
                .about(sector_ref(source, &sector.name)),
            );
        }
    }
}
