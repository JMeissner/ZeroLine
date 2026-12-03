//! Contour lines from the hills: a heightfield (`heights`), traced at every `interval` above
//! the map's elevation (`march`), then simplified, smoothed and rounded for drawing. Every
//! `indexEvery`-th line is an index line, which carries its height as text.

mod heights;
mod march;

use crate::polyline::{length, round, simplify, smooth};
use crate::source::{MapSource, Point};
use crate::style::ContourStyle;

/// Meters a traced line may move when simplified, before it's smoothed.
const SIMPLIFY: f64 = 0.15;
/// Chaikin passes over each line.
const SMOOTHING: u32 = 2;

#[derive(Clone, Debug, PartialEq)]
pub struct Contour {
    /// Meters above sea level.
    pub level: f64,
    pub index: bool,
    pub points: Vec<Point>,
    /// A ring, rather than a line that ends at the map's edge.
    pub closed: bool,
}

/// The contour lines of `source`, a map `size` meters across, lowest level first.
pub fn contours(source: &MapSource, style: &ContourStyle, size: [f64; 2]) -> Vec<Contour> {
    if source.hills.is_empty() || style.interval <= 0.0 || style.resolution <= 0.0 {
        return Vec::new();
    }
    let heights = heights::heights(source, style, size);
    let top = heights.highest();
    let mut out = Vec::new();
    let mut k = (source.elevation / style.interval).floor() + 1.0;
    loop {
        // Rounded so 107.5 isn't 107.49999…
        let level = (k * style.interval * 1e6).round() / 1e6;
        if level >= top {
            break;
        }
        let index_step = style.interval * f64::from(style.index_every.max(1));
        let index = ((level / index_step) - (level / index_step).round()).abs() < 1e-6;
        for (line, closed) in march::trace(&heights, level) {
            let line = smooth(&simplify(&line, closed, SIMPLIFY), closed, SMOOTHING);
            if length(&line, closed) < style.min_length {
                continue;
            }
            let mut points: Vec<Point> = line.into_iter().map(round).collect();
            points.dedup();
            out.push(Contour {
                level,
                index,
                points,
                closed,
            });
        }
        k += 1.0;
    }
    out
}

/// `105`, `102.5`
pub fn level_text(level: f64) -> String {
    format!("{level}")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::style::shipped;

    fn round_hill(height: f64) -> MapSource {
        let points: Vec<[f64; 2]> = (0..12)
            .map(|i| {
                let a = std::f64::consts::TAU * f64::from(i) / 12.0;
                [100.0 + 60.0 * a.cos(), 100.0 + 60.0 * a.sin()]
            })
            .collect();
        serde_json::from_value(json!({
            "format": 1, "name": "Hill", "cellSize": 2, "size": { "width": 200, "height": 200 },
            "elevation": 100,
            "hills": [{ "id": "h1", "height": height, "smooth": true, "points": points }]
        }))
        .unwrap()
    }

    fn distance_from_center(p: &Point) -> f64 {
        ((p[0] - 100.0).powi(2) + (p[1] - 100.0).powi(2)).sqrt()
    }

    #[test]
    fn a_round_hill_gives_closed_rings_at_each_interval() {
        let style = shipped().contours;
        let lines = contours(&round_hill(10.0), &style, [200.0, 200.0]);
        let levels: Vec<f64> = lines.iter().map(|c| c.level).collect();
        assert_eq!(levels, [102.5, 105.0, 107.5]);
        assert!(lines.iter().all(|c| c.closed));
        let index: Vec<bool> = lines.iter().map(|c| c.index).collect();
        assert_eq!(
            index,
            [false, true, false],
            "every 5 m with an interval of 2.5 m"
        );
        // Higher rings lie inside lower ones, all inside the hill's 60 m radius.
        let mean = |c: &Contour| {
            #[allow(clippy::cast_precision_loss)]
            let n = c.points.len() as f64;
            c.points.iter().map(distance_from_center).sum::<f64>() / n
        };
        let radii: Vec<f64> = lines.iter().map(mean).collect();
        assert!(radii.windows(2).all(|w| w[0] > w[1]), "{radii:?}");
        assert!(radii[0] < 60.0 && radii[2] > 5.0, "{radii:?}");
    }

    #[test]
    fn a_ring_is_round_where_the_hill_is() {
        let lines = contours(&round_hill(10.0), &shipped().contours, [200.0, 200.0]);
        let r: Vec<f64> = lines[1].points.iter().map(distance_from_center).collect();
        let (lo, hi) = (
            r.iter().copied().fold(f64::MAX, f64::min),
            r.iter().copied().fold(0.0, f64::max),
        );
        assert!(hi - lo < 3.0, "the 105 m ring wobbles from {lo} to {hi} m");
    }

    #[test]
    fn a_hill_past_the_maps_edge_runs_off_it() {
        // The round hill's center on the left edge: half of it lies off the map.
        let mut hill = round_hill(10.0);
        for p in &mut hill.hills[0].points {
            p[0] -= 100.0;
        }
        let lines = contours(&hill, &shipped().contours, [200.0, 200.0]);
        assert_eq!(lines.len(), 3, "{lines:?}");
        for c in &lines {
            assert!(!c.closed, "the {} m line closes on the map", c.level);
            let reach = c.points.iter().map(|p| p[1]).fold(0.0, f64::max)
                - c.points.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
            // A half ring as tall as the full ring would be wide, not squeezed against the edge.
            let right = c.points.iter().map(|p| p[0]).fold(0.0, f64::max);
            assert!(
                (reach / 2.0 - right).abs() < 3.0,
                "{} m: {reach} tall, {right} out",
                c.level
            );
        }
    }

    #[test]
    fn no_hills_no_lines_and_the_same_lines_every_time() {
        let mut flat = round_hill(10.0);
        flat.hills.clear();
        assert_eq!(
            contours(&flat, &shipped().contours, [200.0, 200.0]),
            Vec::new()
        );
        let a = contours(&round_hill(7.0), &shipped().contours, [200.0, 200.0]);
        assert_eq!(
            a,
            contours(&round_hill(7.0), &shipped().contours, [200.0, 200.0])
        );
    }

    #[test]
    fn level_text_drops_a_whole_numbers_decimals() {
        assert_eq!(level_text(105.0), "105");
        assert_eq!(level_text(102.5), "102.5");
    }
}
