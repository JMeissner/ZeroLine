//! Where a feature is too narrow. A cell is *thick* when a disc `k` cells across, lying wholly
//! inside the feature, covers it; the rest is *thin*. Every corner and tip of a shape is a
//! little thin, so only stretches of thin cells longer than `k` are reported: a corridor
//! narrower than the minimum, not the point of a wood.

use std::collections::VecDeque;

use sim::core::grid::Cell;

/// The thin cells of `cells` (row-major, no repeats) that lie in a thin stretch of more than
/// `k` cells, in row-major order.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss, // offsets of a few cells
    clippy::cast_sign_loss,
    clippy::many_single_char_names // x, y, w, h, k as in the doc
)]
pub fn thin_cells(cells: &[Cell], k: u32) -> Vec<Cell> {
    if cells.is_empty() || k <= 1 {
        return Vec::new();
    }
    let x0 = cells.iter().map(|c| c.x).min().expect("not empty");
    let y0 = cells.iter().map(|c| c.y).min().expect("not empty");
    let w = i64::from(cells.iter().map(|c| c.x).max().expect("not empty") - x0 + 1);
    let h = i64::from(cells.iter().map(|c| c.y).max().expect("not empty") - y0 + 1);
    let local = |c: &Cell| (i64::from(c.x - x0), i64::from(c.y - y0));
    let mut inside = vec![false; (w * h) as usize];
    for c in cells {
        let (x, y) = local(c);
        inside[(y * w + x) as usize] = true;
    }
    let is_inside =
        |x: i64, y: i64| x >= 0 && y >= 0 && x < w && y < h && inside[(y * w + x) as usize];

    // The disc: offsets from its center cell to the cells it covers.
    let radius = f64::from(k - 1) / 2.0;
    let reach = radius.floor() as i64;
    let disc: Vec<(i64, i64)> = (-reach..=reach)
        .flat_map(|dy| (-reach..=reach).map(move |dx| (dx, dy)))
        .filter(|&(dx, dy)| ((dx * dx + dy * dy) as f64) <= radius * radius)
        .collect();

    let mut covered = vec![false; inside.len()];
    for y in 0..h {
        for x in 0..w {
            if disc.iter().all(|&(dx, dy)| is_inside(x + dx, y + dy)) {
                for &(dx, dy) in &disc {
                    covered[((y + dy) * w + x + dx) as usize] = true;
                }
            }
        }
    }

    // Thin stretches: 8-connected groups of thin cells.
    let thin = |i: usize| inside[i] && !covered[i];
    let mut group = vec![usize::MAX; inside.len()];
    let mut sizes = Vec::new();
    for start in 0..inside.len() {
        if !thin(start) || group[start] != usize::MAX {
            continue;
        }
        let id = sizes.len();
        let mut size = 0;
        let mut queue = VecDeque::from([start]);
        group[start] = id;
        while let Some(i) = queue.pop_front() {
            size += 1;
            let (x, y) = (i as i64 % w, i as i64 / w);
            for (dx, dy) in [
                (-1, -1),
                (0, -1),
                (1, -1),
                (-1, 0),
                (1, 0),
                (-1, 1),
                (0, 1),
                (1, 1),
            ] {
                let (nx, ny) = (x + dx, y + dy);
                if nx >= 0 && ny >= 0 && nx < w && ny < h {
                    let j = (ny * w + nx) as usize;
                    if thin(j) && group[j] == usize::MAX {
                        group[j] = id;
                        queue.push_back(j);
                    }
                }
            }
        }
        sizes.push(size);
    }
    cells
        .iter()
        .filter(|c| {
            let (x, y) = local(c);
            let g = group[(y * w + x) as usize];
            g != usize::MAX && sizes[g] > k as usize
        })
        .copied()
        .collect()
}

/// How many cells wide `meters` is, at least 1.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn cells_wide(meters: f64, cell_size: f64) -> u32 {
    (meters / cell_size).ceil().max(1.0) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Vec<Cell> = Vec::new();

    fn block(x0: u32, y0: u32, w: u32, h: u32) -> Vec<Cell> {
        (y0..y0 + h)
            .flat_map(|y| (x0..x0 + w).map(move |x| Cell { x, y }))
            .collect()
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a small radius
    fn disc(r: f64) -> Vec<Cell> {
        let n = (2.0 * r) as u32 + 2;
        block(0, 0, n, n)
            .into_iter()
            .filter(|c| (f64::from(c.x) - r).powi(2) + (f64::from(c.y) - r).powi(2) <= r * r)
            .collect()
    }

    #[test]
    fn a_strip_k_wide_is_thick_and_one_narrower_is_thin() {
        assert_eq!(thin_cells(&block(4, 2, 10, 3), 3), NONE);
        assert_eq!(thin_cells(&block(4, 2, 10, 2), 3).len(), 20);
    }

    #[test]
    fn corners_and_round_edges_are_not_reported() {
        assert_eq!(thin_cells(&block(0, 0, 5, 4), 3), NONE);
        assert_eq!(thin_cells(&disc(6.0), 10), NONE);
    }

    #[test]
    fn a_long_thin_tail_on_a_thick_body_is_found() {
        let mut cells = block(0, 0, 4, 4);
        cells.extend((4..10).map(|x| Cell { x, y: 1 }));
        cells.sort_by_key(|c| (c.y, c.x));
        let thin = thin_cells(&cells, 3);
        assert_eq!(thin, (5..10).map(|x| Cell { x, y: 1 }).collect::<Vec<_>>());
    }

    #[test]
    fn a_short_stub_is_not_reported() {
        let mut cells = block(0, 0, 4, 4);
        cells.extend((4..6).map(|x| Cell { x, y: 1 }));
        cells.sort_by_key(|c| (c.y, c.x));
        assert_eq!(thin_cells(&cells, 3), NONE);
    }

    #[test]
    fn widths_round_up_to_whole_cells() {
        assert_eq!(cells_wide(6.0, 2.0), 3);
        assert_eq!(cells_wide(5.0, 2.0), 3);
        assert_eq!(cells_wide(0.5, 2.0), 1);
    }
}
