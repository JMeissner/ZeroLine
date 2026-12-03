//! The heightfield the contour lines are traced from: open ground at the map's `elevation`,
//! and each hill rising from its edge to its `height` at the point deepest inside it, on a
//! smoothstep, so it has a rounded top and a gentle foot. Nested hills add up. A hill is
//! shaped over its whole outline, also where that lies past the map's edge.

use crate::curve::flatten;
use crate::raster::cells_inside;
use crate::source::{MapSource, Point};
use crate::style::ContourStyle;

/// Heights on a grid of samples `step` meters apart, each at the center of its square.
pub struct Heights {
    pub width: usize,
    pub height: usize,
    pub step: f64,
    pub values: Vec<f64>,
}

impl Heights {
    pub fn at(&self, i: usize, j: usize) -> f64 {
        self.values[j * self.width + i]
    }

    #[allow(clippy::cast_precision_loss)] // a few thousand samples a side
    pub fn position(&self, i: usize, j: usize) -> Point {
        [(i as f64 + 0.5) * self.step, (j as f64 + 0.5) * self.step]
    }

    pub fn highest(&self) -> f64 {
        self.values
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max)
    }
}

/// How wide the blur is, as a share of the hill's depth (the distance from its edge to the
/// point deepest inside): enough to round the ridge where the slopes meet and the steps of
/// the grid, little enough that the lines follow the outline.
const BLUR: f64 = 0.12;
/// Box blur passes: three come close to a Gaussian.
const PASSES: usize = 3;

/// The heights of `source`, a map `size` meters across. A hill that runs past the map's edge
/// is shaped as drawn and cut there, so its lines run off the map.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss
)]
pub fn heights(source: &MapSource, style: &ContourStyle, size: [f64; 2]) -> Heights {
    let step = style.resolution;
    let width = (size[0] / step).ceil().max(1.0) as usize;
    let height = (size[1] / step).ceil().max(1.0) as usize;
    let mut values = vec![source.elevation; width * height];
    for hill in &source.hills {
        if hill.height.is_nan() || hill.height <= 0.0 || hill.points.len() < 3 {
            continue; // reported by the compiler
        }
        let Some(lift) = Lift::of(&flatten(hill.path(), true), step) else {
            continue;
        };
        for y in 0..lift.h {
            for x in 0..lift.w {
                let (gx, gy) = (lift.x0 + x as i64, lift.y0 + y as i64);
                if gx >= 0 && gy >= 0 && (gx as usize) < width && (gy as usize) < height {
                    values[gy as usize * width + gx as usize] += hill.height * lift.at(x, y);
                }
            }
        }
    }
    Heights {
        width,
        height,
        step,
        values,
    }
}

/// How far up one hill each sample is, 0 to 1, in a box of samples around it (in samples
/// of the map's grid, which may lie off the map).
struct Lift {
    x0: i64,
    y0: i64,
    w: usize,
    h: usize,
    values: Vec<f64>,
}

impl Lift {
    fn at(&self, x: usize, y: usize) -> f64 {
        self.values[y * self.w + x]
    }

    /// A smoothstep of each sample's depth inside `ring` over the deepest's, so the hill has
    /// a rounded top and a gentle foot, blurred so the lines come out round, and scaled back
    /// up to 1 at the top. `None` when no sample lies inside.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    fn of(ring: &[Point], step: f64) -> Option<Lift> {
        let (lo, hi) = ring.iter().fold(
            ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]),
            |(lo, hi), p| {
                (
                    [lo[0].min(p[0]), lo[1].min(p[1])],
                    [hi[0].max(p[0]), hi[1].max(p[1])],
                )
            },
        );
        if !(lo[0].is_finite() && lo[1].is_finite() && hi[0].is_finite() && hi[1].is_finite()) {
            return None;
        }
        // The outline's samples with a rim outside, for the distances.
        let (x0, y0) = (
            (lo[0] / step).floor() as i64 - 1,
            (lo[1] / step).floor() as i64 - 1,
        );
        let w = ((hi[0] / step).ceil() as i64 + 1 - x0) as usize;
        let h = ((hi[1] / step).ceil() as i64 + 1 - y0) as usize;
        let origin = [x0 as f64 * step, y0 as f64 * step];
        let local: Vec<Point> = ring
            .iter()
            .map(|p| [p[0] - origin[0], p[1] - origin[1]])
            .collect();
        let cells = cells_inside(&local, step, w as u32, h as u32);
        if cells.is_empty() {
            return None;
        }
        let mut mask = vec![false; w * h];
        for c in &cells {
            mask[c.y as usize * w + c.x as usize] = true;
        }
        let distance = distances(&mask, w, h, step);
        let deepest = distance.iter().copied().fold(0.0, f64::max);
        // Room around for the blur to spread into.
        let r = ((deepest / step * BLUR).round() as usize).max(1);
        let pad = PASSES * r;
        let (pw, ph) = (w + 2 * pad, h + 2 * pad);
        let mut values = vec![0.0; pw * ph];
        for y in 0..h {
            for x in 0..w {
                let t = (distance[y * w + x] / deepest).min(1.0);
                values[(y + pad) * pw + x + pad] = t * t * (3.0 - 2.0 * t);
            }
        }
        for _ in 0..PASSES {
            for row in values.chunks_mut(pw) {
                let blurred = box_blur(row, r);
                row.copy_from_slice(&blurred);
            }
            let mut column = vec![0.0; ph];
            for x in 0..pw {
                for (y, v) in column.iter_mut().enumerate() {
                    *v = values[y * pw + x];
                }
                for (y, v) in box_blur(&column, r).into_iter().enumerate() {
                    values[y * pw + x] = v;
                }
            }
        }
        // The blur lowers the top; the hill still reaches its height.
        let top = values.iter().copied().fold(0.0, f64::max);
        if top > 0.0 {
            for v in &mut values {
                *v /= top;
            }
        }
        Some(Lift {
            x0: x0 - pad as i64,
            y0: y0 - pad as i64,
            w: pw,
            h: ph,
            values,
        })
    }
}

/// Each sample's distance in meters to the nearest sample outside the mask.
fn distances(mask: &[bool], w: usize, h: usize, step: f64) -> Vec<f64> {
    const FAR: f64 = 1e12;
    let mut d2: Vec<f64> = mask.iter().map(|&m| if m { FAR } else { 0.0 }).collect();
    for row in d2.chunks_mut(w) {
        let line = squared_distances(row);
        row.copy_from_slice(&line);
    }
    let mut column = vec![0.0; h];
    for x in 0..w {
        for (y, v) in column.iter_mut().enumerate() {
            *v = d2[y * w + x];
        }
        for (y, v) in squared_distances(&column).into_iter().enumerate() {
            d2[y * w + x] = v;
        }
    }
    d2.into_iter().map(|v| v.sqrt() * step).collect()
}

/// The mean over `2 × r + 1` samples around each, with nothing beyond the ends.
#[allow(clippy::cast_precision_loss)] // a radius of a few samples
fn box_blur(line: &[f64], r: usize) -> Vec<f64> {
    let n = line.len();
    let mut prefix = vec![0.0; n + 1];
    for (i, v) in line.iter().enumerate() {
        prefix[i + 1] = prefix[i] + v;
    }
    let span = (2 * r + 1) as f64;
    (0..n)
        .map(|i| (prefix[(i + r + 1).min(n)] - prefix[i.saturating_sub(r)]) / span)
        .collect()
}

/// The exact squared distance transform of one line (Felzenszwalb and Huttenlocher): for
/// each index, the least `(q − p)² + f[p]` over all `p`.
#[allow(
    clippy::cast_precision_loss, // indices of a few thousand
    clippy::many_single_char_names // the paper's names
)]
fn squared_distances(f: &[f64]) -> Vec<f64> {
    let n = f.len();
    let mut d = vec![0.0; n];
    if n == 0 {
        return d;
    }
    let mut v = vec![0usize; n];
    let mut z = vec![0.0; n + 1];
    let mut k = 0;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;
    let sq = |q: usize| (q * q) as f64;
    for q in 1..n {
        loop {
            let p = v[k];
            let s = ((f[q] + sq(q)) - (f[p] + sq(p))) / (2.0 * (q as f64 - p as f64));
            if s <= z[k] {
                k -= 1;
            } else {
                k += 1;
                v[k] = q;
                z[k] = s;
                z[k + 1] = f64::INFINITY;
                break;
            }
        }
    }
    k = 0;
    for (q, out) in d.iter_mut().enumerate() {
        while z[k + 1] < q as f64 {
            k += 1;
        }
        let p = v[k];
        *out = (q as f64 - p as f64).powi(2) + f[p];
    }
    d
}

#[cfg(test)]
#[allow(clippy::float_cmp)] // exact by construction
mod tests {
    use super::*;

    #[test]
    fn the_distance_transform_of_a_line() {
        let f = [0.0, 1e12, 1e12, 1e12, 0.0, 1e12];
        assert_eq!(squared_distances(&f), [0.0, 1.0, 4.0, 1.0, 0.0, 1.0]);
    }
}
