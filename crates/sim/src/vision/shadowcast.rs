//! Symmetric shadowcasting (Albert Ford, 2020): which cells an eye sees, out to a circular
//! radius. Slopes are integer fractions, so it's identical on every target. Symmetric: if
//! A sees B, B sees A (for floor cells). Blocking cells are visible themselves (you see
//! the tree line, not behind it).

/// A slope `num / den` with `den > 0`.
#[derive(Clone, Copy, Debug)]
struct Slope {
    num: i32,
    den: i32,
}

/// One row of a quadrant, between two slopes.
#[derive(Clone, Copy, Debug)]
struct Row {
    depth: i32,
    start: Slope,
    end: Slope,
}

impl Row {
    /// The first column: `depth × start`, rounded with ties up.
    fn min_col(self) -> i32 {
        (2 * self.depth * self.start.num + self.start.den).div_euclid(2 * self.start.den)
    }

    /// The last column: `depth × end`, rounded with ties down.
    fn max_col(self) -> i32 {
        -(-(2 * self.depth * self.end.num - self.end.den)).div_euclid(2 * self.end.den)
    }

    /// Whether a floor cell's center is inside the row's slopes.
    fn symmetric(self, col: i32) -> bool {
        col * self.start.den >= self.depth * self.start.num
            && col * self.end.den <= self.depth * self.end.num
    }
}

/// The slope to the left edge of a cell.
fn slope(depth: i32, col: i32) -> Slope {
    Slope {
        num: 2 * col - 1,
        den: 2 * depth,
    }
}

/// Calls `reveal` for every cell within `radius` cells of `origin` that the origin sees,
/// including the origin. `blocks` must say `true` outside the grid; `reveal` may be called
/// for cells outside it (blocking ones at the border) and must ignore them. A cell may be
/// revealed more than once.
pub fn cast(
    origin: (i32, i32),
    radius: i32,
    blocks: impl Fn(i32, i32) -> bool,
    mut reveal: impl FnMut(i32, i32),
) {
    let (ox, oy) = origin;
    reveal(ox, oy);
    let r2 = radius * radius;
    let mut rows: Vec<Row> = Vec::new();
    for quadrant in 0..4 {
        let at = |depth: i32, col: i32| match quadrant {
            0 => (ox + col, oy - depth),
            1 => (ox + depth, oy + col),
            2 => (ox + col, oy + depth),
            _ => (ox - depth, oy + col),
        };
        rows.push(Row {
            depth: 1,
            start: Slope { num: -1, den: 1 },
            end: Slope { num: 1, den: 1 },
        });
        while let Some(mut row) = rows.pop() {
            if row.depth > radius {
                continue;
            }
            let mut prev_wall: Option<bool> = None;
            for col in row.min_col()..=row.max_col() {
                let (x, y) = at(row.depth, col);
                let wall = blocks(x, y);
                if (wall || row.symmetric(col)) && col * col + row.depth * row.depth <= r2 {
                    reveal(x, y);
                }
                if prev_wall == Some(true) && !wall {
                    row.start = slope(row.depth, col);
                }
                if prev_wall == Some(false) && wall {
                    rows.push(Row {
                        depth: row.depth + 1,
                        start: row.start,
                        end: slope(row.depth, col),
                    });
                }
                prev_wall = Some(wall);
            }
            if prev_wall == Some(false) {
                rows.push(Row {
                    depth: row.depth + 1,
                    ..row
                });
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::cast_sign_loss)] // test maps index rows with small non-negative i32s
mod tests {
    use super::*;

    /// Runs `cast` on a map of rows (`#` blocks) from the cell marked `@`, and returns the
    /// map with seen cells as `*` (floor) or `#` (wall), unseen as `.`/`x`.
    fn see(rows: &[&str], radius: i32) -> Vec<String> {
        let h = i32::try_from(rows.len()).unwrap();
        let w = i32::try_from(rows[0].len()).unwrap();
        let cell = |x: i32, y: i32| -> u8 { rows[y as usize].as_bytes()[x as usize] };
        let inside = |x: i32, y: i32| (0..w).contains(&x) && (0..h).contains(&y);
        let mut origin = (0, 0);
        for y in 0..h {
            for x in 0..w {
                if cell(x, y) == b'@' {
                    origin = (x, y);
                }
            }
        }
        let mut seen = vec![false; (w * h) as usize];
        cast(
            origin,
            radius,
            |x, y| !inside(x, y) || cell(x, y) == b'#',
            |x, y| {
                if inside(x, y) {
                    seen[(y * w + x) as usize] = true;
                }
            },
        );
        (0..h)
            .map(|y| {
                (0..w)
                    .map(|x| {
                        let s = seen[(y * w + x) as usize];
                        match (cell(x, y), s) {
                            (b'@', _) => '@',
                            (b'#', true) => '#',
                            (b'#', false) => 'x',
                            (_, true) => '*',
                            (_, false) => '.',
                        }
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn open_ground_is_a_disc() {
        let rows = ["........."; 9];
        let mut rows: Vec<String> = rows.iter().map(|r| (*r).to_owned()).collect();
        rows[4] = "....@....".into();
        let r: Vec<&str> = rows.iter().map(String::as_str).collect();
        assert_eq!(
            see(&r, 3),
            [
                ".........",
                "....*....",
                "..*****..",
                "..*****..",
                ".***@***.",
                "..*****..",
                "..*****..",
                "....*....",
                ".........",
            ]
        );
    }

    #[test]
    fn a_wall_casts_a_shadow_and_is_seen_itself() {
        let seen = see(
            &[
                "...........",
                "...........",
                "...#####...",
                "...........",
                ".....@.....",
            ],
            6,
        );
        assert_eq!(&seen[2][3..8], "#####");
        // Straight behind the wall is hidden.
        assert_eq!(&seen[1][4..7], "...");
        assert_eq!(&seen[0][3..8], ".....");
    }

    #[test]
    fn a_pillar_shadow_is_symmetric() {
        let seen = see(
            &[
                ".........",
                ".........",
                ".........",
                "....#....",
                ".........",
                "....@....",
            ],
            8,
        );
        for row in &seen {
            let mirrored: String = row.chars().rev().collect();
            assert_eq!(*row, mirrored);
        }
        assert_eq!(&seen[0][4..5], ".");
    }

    #[test]
    fn seeing_is_symmetric_between_floor_cells() {
        let rows = [
            "..#......#..",
            "......#.....",
            ".#....#..#..",
            "....#.......",
            "..........#.",
            "#.....#.....",
        ];
        let h = i32::try_from(rows.len()).unwrap();
        let w = i32::try_from(rows[0].len()).unwrap();
        let floor = |x: i32, y: i32| rows[y as usize].as_bytes()[x as usize] != b'#';
        let sees = |a: (i32, i32), b: (i32, i32)| {
            let mut found = false;
            cast(
                a,
                20,
                |x, y| !(0..w).contains(&x) || !(0..h).contains(&y) || !floor(x, y),
                |x, y| found |= (x, y) == b,
            );
            found
        };
        for ay in 0..h {
            for ax in 0..w {
                for by in 0..h {
                    for bx in 0..w {
                        if floor(ax, ay) && floor(bx, by) {
                            assert_eq!(
                                sees((ax, ay), (bx, by)),
                                sees((bx, by), (ax, ay)),
                                "{ax},{ay} vs {bx},{by}"
                            );
                        }
                    }
                }
            }
        }
    }
}
