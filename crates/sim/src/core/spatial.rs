//! Spatial hash for neighbor and target queries, rebuilt once per tick.
//!
//! Entries sit in one flat `Vec`, sorted by cell (row by row) and within a cell in the
//! order they were given (store order), with the offset of each row's first entry: no
//! `HashMap`, and no map-sized grid to clear every tick (a large map has hundreds of
//! thousands of cells and a few thousand agents). A query finds the first entry of each
//! row it covers by binary search and walks on to the row's last cell, so the visit order
//! is deterministic: row by row, cell by cell, store order. Entries carry a copy of the
//! position and body radius, so a system can query neighbors while it mutates the agent
//! store.

use crate::core::grid::{Cell, CellRect};
use crate::core::ids::AgentId;
use crate::core::math::{Bounds, Scalar, Vec2};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Entry {
    pub id: AgentId,
    pub pos: Vec2,
    /// Body radius, m.
    pub radius: Scalar,
}

#[derive(Clone, Debug)]
pub struct SpatialHash {
    width: u32,
    height: u32,
    cell_size: Scalar,
    /// For each row of cells, the offset of its first entry in `entries`; one more at the
    /// end, the number of entries.
    rows: Vec<u32>,
    /// Each entry's cell (`y × width + x`), alongside `entries`.
    cells: Vec<u32>,
    entries: Vec<Entry>,
    /// Reused between rebuilds to avoid allocating every tick: `(cell << 32 | order, entry)`.
    scratch: Vec<(u64, Entry)>,
}

impl SpatialHash {
    /// An empty hash over `bounds`. `cell_size` should be at least the largest query radius.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // as `Grid::covering`
    pub fn new(bounds: Bounds, cell_size: Scalar) -> SpatialHash {
        assert!(cell_size > 0.0, "cell size must be positive");
        let height = (bounds.height / cell_size).ceil().max(1.0) as u32;
        SpatialHash {
            width: (bounds.width / cell_size).ceil().max(1.0) as u32,
            height,
            cell_size,
            rows: vec![0; height as usize + 1],
            cells: Vec::new(),
            entries: Vec::new(),
            scratch: Vec::new(),
        }
    }

    /// Replaces the contents with `items`. Their order decides the order within a cell.
    #[allow(clippy::cast_possible_truncation)] // agent counts are far below u32::MAX
    pub fn rebuild(&mut self, items: impl IntoIterator<Item = (AgentId, Vec2, Scalar)>) {
        self.scratch.clear();
        for (order, (id, pos, radius)) in items.into_iter().enumerate() {
            let cell = self.cell_of(pos);
            let index = u64::from(cell.y * self.width + cell.x);
            self.scratch
                .push(((index << 32) | order as u64, Entry { id, pos, radius }));
        }
        // Keys are unique (they hold the order), so an unstable sort is deterministic.
        self.scratch.sort_unstable_by_key(|&(key, _)| key);

        self.rows.fill(0);
        self.cells.clear();
        self.entries.clear();
        for &(key, entry) in &self.scratch {
            let cell = (key >> 32) as u32;
            self.rows[(cell / self.width) as usize + 1] += 1;
            self.cells.push(cell);
            self.entries.push(entry);
        }
        // Counts per row become each row's first offset.
        for y in 1..self.rows.len() {
            self.rows[y] += self.rows[y - 1];
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Calls `visit` for every entry within `radius` of `center` (inclusive), including an
    /// entry at `center` itself. Callers that want "neighbors" skip their own ID.
    pub fn for_each_within(&self, center: Vec2, radius: Scalar, mut visit: impl FnMut(&Entry)) {
        let r2 = radius * radius;
        let area = self.cells_around(center, radius);
        for y in area.min.y..=area.max.y {
            let (start, end) = (
                self.rows[y as usize] as usize,
                self.rows[y as usize + 1] as usize,
            );
            let (first, last) = (y * self.width + area.min.x, y * self.width + area.max.x);
            let row = &self.cells[start..end];
            let from = start + row.partition_point(|&c| c < first);
            for (entry, &cell) in self.entries[from..end].iter().zip(&self.cells[from..end]) {
                if cell > last {
                    break;
                }
                if (entry.pos - center).length_squared() <= r2 {
                    visit(entry);
                }
            }
        }
    }

    /// The cell containing `pos`, clamped to the grid (as `Grid::cell_of`).
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn cell_of(&self, pos: Vec2) -> Cell {
        // `as u32` saturates (negative → 0), identically on every target.
        let x = ((pos.x / self.cell_size) as u32).min(self.width - 1);
        let y = ((pos.y / self.cell_size) as u32).min(self.height - 1);
        Cell { x, y }
    }

    fn cells_around(&self, center: Vec2, radius: Scalar) -> CellRect {
        let r = Vec2 {
            x: radius,
            y: radius,
        };
        CellRect {
            min: self.cell_of(center - r),
            max: self.cell_of(center + r),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::math::vec2;
    use proptest::prelude::*;
    use slotmap::SlotMap;

    const BOUNDS: Bounds = Bounds {
        width: 40.0,
        height: 30.0,
    };
    const CELL: Scalar = 4.0;

    fn build(positions: &[Vec2]) -> (SpatialHash, Vec<(AgentId, Vec2)>) {
        let mut keys: SlotMap<AgentId, ()> = SlotMap::with_key();
        let items: Vec<_> = positions.iter().map(|&p| (keys.insert(()), p)).collect();
        let mut hash = SpatialHash::new(BOUNDS, CELL);
        hash.rebuild(items.iter().map(|&(id, p)| (id, p, 0.5)));
        (hash, items)
    }

    fn query(hash: &SpatialHash, center: Vec2, radius: Scalar) -> Vec<AgentId> {
        let mut found = Vec::new();
        hash.for_each_within(center, radius, |e| found.push(e.id));
        found
    }

    #[test]
    fn finds_neighbors_and_skips_far_ones() {
        let (hash, items) = build(&[vec2(10.0, 10.0), vec2(11.0, 10.0), vec2(30.0, 25.0)]);
        let found = query(&hash, vec2(10.0, 10.0), 2.0);
        assert_eq!(found, [items[0].0, items[1].0]);
        assert_eq!(hash.len(), 3);
    }

    #[test]
    fn keeps_input_order_within_a_cell() {
        let (hash, items) = build(&[vec2(1.0, 1.0), vec2(2.0, 2.0), vec2(1.5, 1.5)]);
        let found = query(&hash, vec2(1.5, 1.5), 3.0);
        assert_eq!(found, [items[0].0, items[1].0, items[2].0]);
    }

    #[test]
    fn rebuild_replaces_old_contents() {
        let (mut hash, items) = build(&[vec2(1.0, 1.0), vec2(20.0, 20.0)]);
        hash.rebuild([(items[1].0, vec2(1.0, 1.0), 0.5)]);
        assert_eq!(query(&hash, vec2(1.0, 1.0), 1.0), [items[1].0]);
        assert_eq!(hash.len(), 1);
    }

    fn position() -> impl Strategy<Value = Vec2> {
        prop_oneof![
            // Anywhere, including a little outside the bounds.
            (-2.0f32..42.0, -2.0f32..32.0).prop_map(|(x, y)| vec2(x, y)),
            // Exactly on cell edges and on the bounds.
            (0u8..=10, 0u8..=7)
                .prop_map(|(x, y)| vec2(Scalar::from(x) * CELL, Scalar::from(y) * CELL)),
        ]
    }

    proptest! {
        #[test]
        fn matches_a_brute_force_scan(
            positions in prop::collection::vec(position(), 0..200),
            center in position(),
            radius in 0.0f32..4.0,
        ) {
            let (hash, items) = build(&positions);
            let mut found = query(&hash, center, radius);
            let mut expected: Vec<AgentId> = items
                .iter()
                .filter(|(_, p)| (*p - center).length_squared() <= radius * radius)
                .map(|(id, _)| *id)
                .collect();
            found.sort();
            expected.sort();
            prop_assert_eq!(found, expected);
        }
    }
}
