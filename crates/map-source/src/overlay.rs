//! What the previews add to the map's look: the grid the simulation sees, sector borders and
//! points, and feature ids on a coordinate grid, so a map can be checked (and read by Claude)
//! from a picture. Not part of the game's look, so its colours live here, not in the style.

use sim::map::{MapDef, Terrain};

use crate::curve::flatten;
use crate::drawing::Figure;
use crate::polyline::{length, point_at, round};
use crate::source::{MapSource, Point};
use crate::style::{Halo, MapStyle};

const BORDER: &str = "#8b1e3f";
const ENTRY: &str = "#c0392b";
const RALLY: &str = "#1f5fa8";
const STAGING: &str = "#7a4fa3";
const AIR_ENTRY: &str = "#2a7f8f";
const ID: &str = "#c2185b";
const GRID_LINES: &str = "#000000";
/// Meters between the lines of the coordinate grid.
const GRID_STEP: f64 = 50.0;

fn halo() -> Halo {
    Halo {
        color: "#ffffff".into(),
        width: 0.6,
    }
}

fn text(text: &str, at: Point, size: f64, color: &str) -> Figure {
    Figure::Text {
        text: text.to_owned(),
        at: round(at),
        angle: 0.0,
        size,
        color: color.to_owned(),
        halo: Some(halo()),
    }
}

fn stroke(points: Vec<Point>, width: f64, color: &str, alpha: f64) -> Figure {
    Figure::Stroke {
        points,
        closed: false,
        width,
        color: color.to_owned(),
        alpha,
        dash: Vec::new(),
    }
}

fn fill(points: Vec<Point>, color: &str, alpha: f64) -> Figure {
    Figure::Fill {
        points,
        color: color.to_owned(),
        alpha,
    }
}

/// Each cell in the colour of its terrain: what the simulation sees.
#[allow(clippy::cast_precision_loss)] // map sides are at most 1,536 cells
pub fn grid(def: &MapDef, style: &MapStyle) -> Vec<Figure> {
    let cell = f64::from(def.cell_size);
    let terrain_of = |c: char| {
        def.legend
            .iter()
            .find(|l| l.symbol.starts_with(c))
            .map_or(Terrain::Open, |l| l.terrain)
    };
    let paint = |t: Terrain| match t {
        Terrain::Open => (style.background.clone(), 1.0),
        Terrain::Road => ("#ffffff".to_owned(), 1.0),
        Terrain::Hill => (style.contours.color.clone(), 0.6),
        _ => style
            .areas
            .get(t.name())
            .map_or((style.background.clone(), 1.0), |a| {
                (a.fill.clone(), a.alpha)
            }),
    };
    let mut out = Vec::new();
    for (y, row) in def.terrain.iter().enumerate() {
        let row: Vec<Terrain> = row.chars().map(terrain_of).collect();
        let mut start = 0;
        for x in 1..=row.len() {
            if x == row.len() || row[x] != row[start] {
                if row[start] != Terrain::Open {
                    let (x0, x1, y0, y1) = (
                        start as f64 * cell,
                        x as f64 * cell,
                        y as f64 * cell,
                        (y + 1) as f64 * cell,
                    );
                    let (color, alpha) = paint(row[start]);
                    out.push(fill(
                        vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
                        &color,
                        alpha,
                    ));
                }
                start = x;
            }
        }
    }
    out
}

/// The lines between cells of different sectors, merged into straight runs.
#[allow(clippy::cast_precision_loss)] // map sides are at most 1,536 cells
fn borders(rows: &[Vec<char>], w: usize, h: usize, cell: f64) -> Vec<Figure> {
    let mut out = Vec::new();
    let mut line = |a: [usize; 2], b: [usize; 2]| {
        out.push(stroke(
            vec![
                [a[0] as f64 * cell, a[1] as f64 * cell],
                [b[0] as f64 * cell, b[1] as f64 * cell],
            ],
            0.8,
            BORDER,
            0.9,
        ));
    };
    // Along each column boundary, then each row boundary: runs of cells whose neighbour
    // across it is in another sector.
    for x in 1..w {
        let mut start = None;
        for y in 0..=h {
            let border = rows.get(y).is_some_and(|row| row[x - 1] != row[x]);
            match (border, start) {
                (true, None) => start = Some(y),
                (false, Some(y0)) => {
                    line([x, y0], [x, y]);
                    start = None;
                }
                _ => {}
            }
        }
    }
    for y in 1..h {
        let mut start = None;
        for x in 0..=w {
            let border = x < w && rows[y - 1][x] != rows[y][x];
            match (border, start) {
                (true, None) => start = Some(x),
                (false, Some(x0)) => {
                    line([x0, y], [x, y]);
                    start = None;
                }
                _ => {}
            }
        }
    }
    out
}

/// Sector borders and names, and the entries, rally and staging points and air entries with
/// their names.
#[allow(clippy::cast_precision_loss)] // map sides are at most 1,536 cells
pub fn sectors(def: &MapDef) -> Vec<Figure> {
    let cell = f64::from(def.cell_size);
    let rows: Vec<Vec<char>> = def
        .sector_grid
        .iter()
        .map(|r| r.chars().collect())
        .collect();
    let (w, h) = (def.width as usize, def.height as usize);
    let mut out = borders(&rows, w, h, cell);
    for s in &def.sectors {
        let key = s.key.chars().next().unwrap_or(' ');
        let (mut sum, mut n) = ([0.0, 0.0], 0.0);
        for (y, row) in rows.iter().enumerate() {
            for (x, &k) in row.iter().enumerate() {
                if k == key {
                    sum = [
                        sum[0] + (x as f64 + 0.5) * cell,
                        sum[1] + (y as f64 + 0.5) * cell,
                    ];
                    n += 1.0;
                }
            }
        }
        if n > 0.0 {
            out.push(text(&s.name, [sum[0] / n, sum[1] / n], 7.0, BORDER));
        }
    }
    let marker = |out: &mut Vec<Figure>, at: Point, shape: &[Point], color: &str, name: &str| {
        let points = shape
            .iter()
            .map(|p| round([at[0] + p[0], at[1] + p[1]]))
            .collect();
        out.push(fill(points, color, 1.0));
        out.push(text(name, [at[0], at[1] - 4.5], 3.5, color));
    };
    let triangle = [[0.0, -2.0], [2.0, 1.5], [-2.0, 1.5]];
    let square = [[-1.6, -1.6], [1.6, -1.6], [1.6, 1.6], [-1.6, 1.6]];
    let diamond = [[0.0, -2.0], [2.0, 0.0], [0.0, 2.0], [-2.0, 0.0]];
    for e in &def.entries {
        marker(
            &mut out,
            [f64::from(e.at.x), f64::from(e.at.y)],
            &triangle,
            ENTRY,
            &e.name,
        );
    }
    for r in &def.rally_points {
        marker(
            &mut out,
            [f64::from(r.at.x), f64::from(r.at.y)],
            &square,
            RALLY,
            &r.name,
        );
    }
    for s in &def.staging_points {
        marker(
            &mut out,
            [f64::from(s.at.x), f64::from(s.at.y)],
            &diamond,
            STAGING,
            &s.name,
        );
    }
    let plane = [[0.0, -2.4], [2.4, 0.6], [0.0, 0.0], [-2.4, 0.6]];
    for a in &def.air_entries {
        marker(
            &mut out,
            [f64::from(a.at.x), f64::from(a.at.y)],
            &plane,
            AIR_ENTRY,
            &a.name,
        );
    }
    out
}

/// A coordinate grid every 50 m with its values at the top and left, and every feature's id
/// where the feature is.
pub fn ids(source: &MapSource, size: [f64; 2]) -> Vec<Figure> {
    let mut out = Vec::new();
    let mut v = GRID_STEP;
    while v < size[0] {
        out.push(stroke(vec![[v, 0.0], [v, size[1]]], 0.3, GRID_LINES, 0.25));
        out.push(text(&format!("{v}"), [v, 3.0], 3.5, GRID_LINES));
        v += GRID_STEP;
    }
    v = GRID_STEP;
    while v < size[1] {
        out.push(stroke(vec![[0.0, v], [size[0], v]], 0.3, GRID_LINES, 0.25));
        out.push(text(&format!("{v}"), [5.0, v], 3.5, GRID_LINES));
        v += GRID_STEP;
    }
    let middle = |ring: &[Point]| {
        #[allow(clippy::cast_precision_loss)] // a few hundred points
        let n = ring.len().max(1) as f64;
        [
            ring.iter().map(|p| p[0]).sum::<f64>() / n,
            ring.iter().map(|p| p[1]).sum::<f64>() / n,
        ]
    };
    let halfway = |line: &[Point]| point_at(line, false, length(line, false) / 2.0);
    let mut id = |id: &str, at: Point| out.push(text(id, at, 3.5, ID));
    for a in source.areas.iter().filter(|a| a.points.len() >= 3) {
        id(&a.id, middle(&flatten(a.path(), true)));
    }
    for h in source.hills.iter().filter(|h| h.points.len() >= 3) {
        id(&h.id, middle(&flatten(h.path(), true)));
    }
    for s in source.sectors.iter().filter(|s| s.points.len() >= 3) {
        id(&s.id, middle(&flatten(s.path(), true)));
    }
    for l in source.lines.iter().filter(|l| l.points.len() >= 2) {
        id(&l.id, halfway(&flatten(l.path(), false)));
    }
    for r in source.roads.iter().filter(|r| r.points.len() >= 2) {
        id(&r.id, halfway(&flatten(r.path(), false)));
    }
    for a in source.approaches.iter().filter(|a| a.points.len() >= 2) {
        id(&a.id, halfway(&flatten(a.path(), false)));
    }
    for (fid, [x, y, w, h]) in source
        .buildings
        .iter()
        .map(|b| (&b.id, b.rect))
        .chain(source.bridges.iter().map(|b| (&b.id, b.rect)))
    {
        id(fid, [x + w / 2.0, y + h / 2.0]);
    }
    for p in &source.points {
        id(&p.id, [p.at[0], p.at[1] + 4.0]);
    }
    for l in &source.labels {
        id(&l.id, [l.at[0], l.at[1] + 6.0]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::shipped;

    fn small() -> (MapSource, MapDef) {
        let text = include_str!("../tests/maps/small.map.json");
        let source = crate::parse(text).unwrap();
        let c = crate::compile(&source, &shipped()).ok().unwrap();
        (source, c.def)
    }

    #[test]
    fn the_grid_has_a_rectangle_per_run_of_non_open_cells() {
        let (_, def) = small();
        let figures = grid(&def, &shipped());
        let runs: usize = def
            .terrain
            .iter()
            .map(|row| {
                let chars: Vec<char> = row.chars().collect();
                (0..chars.len())
                    .filter(|&x| chars[x] != '.' && (x == 0 || chars[x - 1] != chars[x]))
                    .count()
            })
            .sum();
        assert_eq!(figures.len(), runs);
    }

    #[test]
    fn sectors_show_one_border_and_every_name() {
        let (_, def) = small();
        let figures = sectors(&def);
        let borders = figures
            .iter()
            .filter(|f| matches!(f, Figure::Stroke { .. }))
            .count();
        assert_eq!(borders, 1, "West and East meet along one straight line");
        let names: Vec<&str> = figures
            .iter()
            .filter_map(|f| match f {
                Figure::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            names,
            [
                "West",
                "East",
                "East road",
                "West square",
                "East square",
                "Wood edge"
            ]
        );
    }

    #[test]
    fn every_feature_gets_its_id() {
        let (source, _) = small();
        let figures = ids(&source, [80.0, 48.0]);
        for feature in [
            "a1", "a2", "h1", "l1", "l2", "r1", "b1", "b2", "x1", "s1", "s2", "p1", "ap1", "t1",
        ] {
            assert!(
                figures
                    .iter()
                    .any(|f| matches!(f, Figure::Text { text, .. } if text == feature)),
                "{feature}"
            );
        }
    }
}
