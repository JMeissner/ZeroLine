//! The heightfield the contour lines are traced from: open ground at the map's `elevation`,
//! and each hill rising from its edge to its `height` at the point deepest inside it, on a
//! smoothstep, so it has a rounded top and a gentle foot. Nested hills add up.

use sim::core::grid::Cell;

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

/// The heights of `source`, a map `size` meters across.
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
        let ring = flatten(hill.path(), true);
        let cells = cells_inside(&ring, step, width as u32, height as u32);
        let Some(shape) = HillBox::of(&cells) else {
            continue;
        };
        let lift = shape.lift(step);
        for y in 0..shape.h {
            for x in 0..shape.w {
                let (gx, gy) = (shape.x0 + x as i64, shape.y0 + y as i64);
                if gx >= 0 && gy >= 0 && (gx as usize) < width && (gy as usize) < height {
                    values[gy as usize * width + gx as usize] +=
                        hill.height * lift[y * shape.w + x];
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

/// A hill's samples in a box with room around them for the blur, so the box's rim is
/// outside.
struct HillBox {
    x0: i64,
    y0: i64,
    w: usize,
    h: usize,
    mask: Vec<bool>,
    /// Samples the blur reaches on each side.
    blur: usize,
}

impl HillBox {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_possible_wrap
    )]
    fn of(cells: &[Cell]) -> Option<HillBox> {
        let (lo_x, hi_x) = (
            cells.iter().map(|c| c.x).min()?,
            cells.iter().map(|c| c.x).max()?,
        );
        let (lo_y, hi_y) = (
            cells.iter().map(|c| c.y).min()?,
            cells.iter().map(|c| c.y).max()?,
        );
        // About a quarter of the depth of the hill, which is about half its narrower side.
        let narrow = (hi_x - lo_x).min(hi_y - lo_y) as usize + 1;
        let blur = (narrow / 8).max(1);
        let pad = (3 * blur + 1) as i64;
        let (x0, y0) = (i64::from(lo_x) - pad, i64::from(lo_y) - pad);
        let w = (hi_x - lo_x) as usize + 1 + 2 * pad as usize;
        let h = (hi_y - lo_y) as usize + 1 + 2 * pad as usize;
        let mut mask = vec![false; w * h];
        for c in cells {
            mask[(i64::from(c.y) - y0) as usize * w + (i64::from(c.x) - x0) as usize] = true;
        }
        Some(HillBox {
            x0,
            y0,
            w,
            h,
            mask,
            blur,
        })
    }

    /// How far up the hill each sample is, 0 to 1: a smoothstep of its depth inside the hill
    /// over the deepest's, blurred three times so the lines come out round, and scaled back
    /// up to 1 at the top.
    fn lift(&self, step: f64) -> Vec<f64> {
        let distance = self.distances(step);
        let deepest = distance.iter().copied().fold(0.0, f64::max);
        let mut lift: Vec<f64> = distance
            .iter()
            .map(|&d| {
                let t = if deepest > 0.0 {
                    (d / deepest).min(1.0)
                } else {
                    0.0
                };
                t * t * (3.0 - 2.0 * t)
            })
            .collect();
        for _ in 0..3 {
            for row in lift.chunks_mut(self.w) {
                let blurred = box_blur(row, self.blur);
                row.copy_from_slice(&blurred);
            }
            let mut column = vec![0.0; self.h];
            for x in 0..self.w {
                for (y, v) in column.iter_mut().enumerate() {
                    *v = lift[y * self.w + x];
                }
                for (y, v) in box_blur(&column, self.blur).into_iter().enumerate() {
                    lift[y * self.w + x] = v;
                }
            }
        }
        // The blur lowers the top; the hill still reaches its height.
        let top = lift.iter().copied().fold(0.0, f64::max);
        if top > 0.0 {
            for v in &mut lift {
                *v /= top;
            }
        }
        lift
    }

    /// Each sample's distance in meters to the nearest sample outside.
    fn distances(&self, step: f64) -> Vec<f64> {
        const FAR: f64 = 1e12;
        let mut d2: Vec<f64> = self
            .mask
            .iter()
            .map(|&m| if m { FAR } else { 0.0 })
            .collect();
        for row in d2.chunks_mut(self.w) {
            let line = squared_distances(row);
            row.copy_from_slice(&line);
        }
        let mut column = vec![0.0; self.h];
        for x in 0..self.w {
            for (y, v) in column.iter_mut().enumerate() {
                *v = d2[y * self.w + x];
            }
            for (y, v) in squared_distances(&column).into_iter().enumerate() {
                d2[y * self.w + x] = v;
            }
        }
        d2.into_iter().map(|v| v.sqrt() * step).collect()
    }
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
