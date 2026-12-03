//! Marching squares: the lines where the heightfield crosses one level, joined across cells
//! into rings (closed) and lines that end at the map's edge (open). Saddles are decided by
//! the height at the square's center. Everything is visited in index order, so the result
//! is the same every time.

use super::heights::Heights;
use crate::source::Point;

const NONE: u32 = u32::MAX;

/// Which two edges of a square a piece of line joins: top, right, bottom, left.
#[derive(Clone, Copy)]
enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

/// The lines at `level`, each with whether it's a ring.
pub fn trace(h: &Heights, level: f64) -> Vec<(Vec<Point>, bool)> {
    if h.width < 2 || h.height < 2 {
        return Vec::new();
    }
    let edges = Edges { h };
    let mut pieces: Vec<[u32; 2]> = Vec::new();
    for j in 0..h.height - 1 {
        for i in 0..h.width - 1 {
            for (a, b) in square(h, i, j, level) {
                pieces.push([edges.id(i, j, a), edges.id(i, j, b)]);
            }
        }
    }
    join(&pieces, edges.count(), |e| edges.point(e, level))
}

/// The pieces of line in square (i, j), by the sides they join.
fn square(h: &Heights, i: usize, j: usize, level: f64) -> Vec<(Side, Side)> {
    use Side::{Bottom, Left, Right, Top};
    let corners = [
        h.at(i, j),
        h.at(i + 1, j),
        h.at(i + 1, j + 1),
        h.at(i, j + 1),
    ];
    let bit = |v: f64| u8::from(v >= level);
    let case = bit(corners[0]) << 3 | bit(corners[1]) << 2 | bit(corners[2]) << 1 | bit(corners[3]);
    let high_center = corners.iter().sum::<f64>() / 4.0 >= level;
    match case {
        1 | 14 => vec![(Left, Bottom)],
        2 | 13 => vec![(Bottom, Right)],
        3 | 12 => vec![(Left, Right)],
        4 | 11 => vec![(Top, Right)],
        6 | 9 => vec![(Top, Bottom)],
        7 | 8 => vec![(Left, Top)],
        // Top-right and bottom-left high.
        5 if high_center => vec![(Left, Top), (Bottom, Right)],
        5 => vec![(Top, Right), (Left, Bottom)],
        // Top-left and bottom-right high.
        10 if high_center => vec![(Top, Right), (Left, Bottom)],
        10 => vec![(Left, Top), (Bottom, Right)],
        _ => Vec::new(),
    }
}

/// The grid's edges, numbered: the horizontal ones row by row, then the vertical ones.
struct Edges<'a> {
    h: &'a Heights,
}

impl Edges<'_> {
    fn horizontal(&self) -> usize {
        (self.h.width - 1) * self.h.height
    }

    fn count(&self) -> usize {
        self.horizontal() + self.h.width * (self.h.height - 1)
    }

    #[allow(clippy::cast_possible_truncation)] // at most a few million edges
    fn id(&self, i: usize, j: usize, side: Side) -> u32 {
        let w = self.h.width;
        let id = match side {
            Side::Top => j * (w - 1) + i,
            Side::Bottom => (j + 1) * (w - 1) + i,
            Side::Left => self.horizontal() + j * w + i,
            Side::Right => self.horizontal() + j * w + i + 1,
        };
        id as u32
    }

    /// Where the level crosses edge `e`.
    #[allow(clippy::many_single_char_names)] // grid indices
    fn point(&self, e: u32, level: f64) -> Point {
        let (w, e) = (self.h.width, e as usize);
        let (a, b) = if e < self.horizontal() {
            let (j, i) = (e / (w - 1), e % (w - 1));
            ((i, j), (i + 1, j))
        } else {
            let e = e - self.horizontal();
            let (j, i) = (e / w, e % w);
            ((i, j), (i, j + 1))
        };
        let (va, vb) = (self.h.at(a.0, a.1), self.h.at(b.0, b.1));
        // Only edges the level crosses get here, so their ends differ.
        let t = (level - va) / (vb - va);
        let (pa, pb) = (self.h.position(a.0, a.1), self.h.position(b.0, b.1));
        [pa[0] + t * (pb[0] - pa[0]), pa[1] + t * (pb[1] - pa[1])]
    }
}

/// Joins pieces that share an edge into lines: first those that start at an edge with one
/// piece (they end at the map's edge), then the rings.
fn join(
    pieces: &[[u32; 2]],
    edge_count: usize,
    point: impl Fn(u32) -> Point,
) -> Vec<(Vec<Point>, bool)> {
    let mut at = vec![[NONE; 2]; edge_count];
    for (k, piece) in pieces.iter().enumerate() {
        #[allow(clippy::cast_possible_truncation)] // at most a few million pieces
        let k = k as u32;
        for &e in piece {
            let slot = &mut at[e as usize];
            if slot[0] == NONE {
                slot[0] = k;
            } else {
                slot[1] = k;
            }
        }
    }
    let mut used = vec![false; pieces.len()];
    let mut lines = Vec::new();
    let walk = |start_edge: u32, start: usize, used: &mut Vec<bool>| {
        let mut points = vec![point(start_edge)];
        let (mut edge, mut piece) = (start_edge, start);
        loop {
            used[piece] = true;
            let [a, b] = pieces[piece];
            edge = if a == edge { b } else { a };
            points.push(point(edge));
            let next = at[edge as usize]
                .into_iter()
                .find(|&k| k != NONE && !used[k as usize]);
            match next {
                Some(k) => piece = k as usize,
                None => break,
            }
        }
        let closed = edge == start_edge && points.len() > 2;
        if closed {
            points.pop();
        }
        (points, closed)
    };
    for (k, piece) in pieces.iter().enumerate() {
        for &e in piece {
            let ends_here = at[e as usize][1] == NONE;
            if ends_here && !used[k] {
                lines.push(walk(e, k, &mut used));
            }
        }
    }
    for k in 0..pieces.len() {
        if !used[k] {
            lines.push(walk(pieces[k][0], k, &mut used));
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(width: usize, height: usize, f: impl Fn(f64, f64) -> f64) -> Heights {
        let mut values = Vec::new();
        for j in 0..height {
            for i in 0..width {
                #[allow(clippy::cast_precision_loss)]
                values.push(f(i as f64 + 0.5, j as f64 + 0.5));
            }
        }
        Heights {
            width,
            height,
            step: 1.0,
            values,
        }
    }

    #[test]
    fn a_peak_gives_one_ring_around_it() {
        let h = field(21, 21, |x, y| {
            10.0 - ((x - 10.5).powi(2) + (y - 10.5).powi(2)).sqrt()
        });
        let lines = trace(&h, 5.0);
        assert_eq!(lines.len(), 1);
        let (ring, closed) = &lines[0];
        assert!(closed);
        for p in ring {
            let r = ((p[0] - 10.5).powi(2) + (p[1] - 10.5).powi(2)).sqrt();
            assert!((r - 5.0).abs() < 0.3, "{p:?} is {r} from the peak");
        }
    }

    #[test]
    fn a_slope_gives_one_line_from_edge_to_edge() {
        let h = field(10, 6, |x, _| x);
        let lines = trace(&h, 4.25);
        assert_eq!(lines.len(), 1);
        let (line, closed) = &lines[0];
        assert!(!closed);
        assert_eq!(line.len(), 6);
        assert!(line.iter().all(|p| (p[0] - 4.25).abs() < 1e-9));
    }

    #[test]
    fn a_level_above_everything_gives_nothing() {
        let h = field(5, 5, |x, y| x + y);
        assert_eq!(trace(&h, 100.0), Vec::<(Vec<Point>, bool)>::new());
    }
}
