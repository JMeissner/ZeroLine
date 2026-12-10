//! Casts kept from one vision period to the next. What an eye sees depends only on its sight
//! cell, its radius, what stops it (`Looks`) and the sight grid, not on its side or who
//! looks: most eyes stand still (a defense at its posts, a garrison, attackers stopped in
//! contact), so most casts repeat the last one exactly. Each is kept as a bit window over
//! its square (clipped to the grid) and `OR`ed into the fog row by row instead of cast again.
//!
//! A window is forgotten when the ground under it changes (`forget`), or when no eye used
//! it for a whole period (`prune`). The fog it gives is the fog a cast gives, so nothing
//! downstream can tell: derived data, not hashed.

use std::collections::BTreeMap;

use crate::core::clock::Tick;
use crate::core::grid::CellRect;
use crate::vision::fog::Bits;
use crate::vision::{Eye, Looks, SightGrid, VISION_PERIOD};

#[derive(Clone, Debug, Default)]
pub struct Sightlines {
    kept: BTreeMap<Look, Seen>,
}

/// An eye without its side: what decides what it sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Look {
    x: i32,
    y: i32,
    radius: i32,
    looks: Looks,
}

/// One cast, over the cells `x0..x0 + width` and its rows from `y0` on: `stride` words per
/// row, bit `i % 64` of word `i / 64` for the row's `i`-th cell.
#[derive(Clone, Debug)]
struct Seen {
    x0: u32,
    y0: u32,
    width: u32,
    stride: usize,
    bits: Vec<u64>,
    /// The last tick an eye used it.
    used: Tick,
}

impl Sightlines {
    /// Sets in `into` every cell `eye` sees, from the kept cast if there is one.
    pub(super) fn reveal(&mut self, eye: Eye, sight: &SightGrid, into: &mut Bits, now: Tick) {
        let look = Look {
            x: eye.x,
            y: eye.y,
            radius: eye.radius,
            looks: eye.looks,
        };
        let seen = self
            .kept
            .entry(look)
            .or_insert_with(|| Seen::cast(eye, sight));
        seen.used = now;
        seen.or_into(into);
    }

    /// Forgets every cast whose square overlaps `area` (sight cells whose sight changed).
    #[allow(clippy::cast_possible_wrap)] // sight grids are at most a few thousand cells a side
    pub(super) fn forget(&mut self, area: CellRect) {
        self.kept.retain(|look, _| {
            let r = look.radius;
            look.x + r < area.min.x as i32
                || look.x - r > area.max.x as i32
                || look.y + r < area.min.y as i32
                || look.y - r > area.max.y as i32
        });
    }

    /// Forgets the casts no eye used in the last period.
    pub(super) fn prune(&mut self, now: Tick) {
        self.kept
            .retain(|_, seen| now.0.saturating_sub(seen.used.0) < VISION_PERIOD);
    }

    /// How many casts are kept (for tests).
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.kept.len()
    }
}

impl Seen {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        clippy::cast_sign_loss
    )]
    fn cast(eye: Eye, sight: &SightGrid) -> Seen {
        let (w, h) = (sight.width() as i32, sight.height() as i32);
        let (x0, x1) = ((eye.x - eye.radius).max(0), (eye.x + eye.radius).min(w - 1));
        let (y0, y1) = ((eye.y - eye.radius).max(0), (eye.y + eye.radius).min(h - 1));
        let (width, height) = ((x1 - x0 + 1).max(0) as u32, (y1 - y0 + 1).max(0) as u32);
        let stride = width.div_ceil(64) as usize;
        let mut bits = vec![0u64; stride * height as usize];
        eye.cast(sight, |x, y| {
            if (x0..=x1).contains(&x) && (y0..=y1).contains(&y) {
                let (cx, cy) = ((x - x0) as usize, (y - y0) as usize);
                bits[cy * stride + cx / 64] |= 1 << (cx % 64);
            }
        });
        Seen {
            x0: x0 as u32,
            y0: y0 as u32,
            width,
            stride,
            bits,
            used: Tick(0),
        }
    }

    fn or_into(&self, into: &mut Bits) {
        if self.width == 0 {
            return;
        }
        for (row, words) in self.bits.chunks_exact(self.stride).enumerate() {
            #[allow(clippy::cast_possible_truncation)] // window rows fit the grid
            let y = self.y0 + row as u32;
            into.or_run(self.x0, y, words);
        }
    }
}
