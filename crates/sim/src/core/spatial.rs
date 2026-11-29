//! Spatial hash for neighbor and target queries, rebuilt once per tick.
//!
//! A uniform grid of buckets filled by counting sort: no `HashMap`, no per-cell `Vec`.
//! Entries sit in one flat `Vec`, sorted by cell, and within a cell in the order they
//! were given (store order). Queries walk cells row by row, so the visit order is
//! deterministic. Entries carry a copy of the position and body radius, so a system can
//! query neighbors while it mutates the agent store.

use crate::core::grid::{Cell, Grid};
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
    /// For each cell, the offset of its first entry in `entries`.
    starts: Grid<u32>,
    entries: Vec<Entry>,
    /// Reused between rebuilds to avoid allocating every tick.
    scratch: Vec<(usize, Entry)>,
    cursors: Vec<u32>,
}

impl SpatialHash {
    /// An empty hash over `bounds`. `cell_size` should be at least the largest query radius.
    pub fn new(bounds: Bounds, cell_size: Scalar) -> SpatialHash {
        SpatialHash {
            starts: Grid::covering(bounds, cell_size, 0),
            entries: Vec::new(),
            scratch: Vec::new(),
            cursors: Vec::new(),
        }
    }

    /// Replaces the contents with `items`. Their order decides the order within a cell.
    #[allow(clippy::cast_possible_truncation)] // agent counts are far below u32::MAX
    pub fn rebuild(&mut self, items: impl IntoIterator<Item = (AgentId, Vec2, Scalar)>) {
        // 1. Count entries per cell.
        self.starts.fill(0);
        self.scratch.clear();
        for (id, pos, radius) in items {
            let cell = self.starts.index(self.starts.cell_of(pos));
            self.starts.as_mut_slice()[cell] += 1;
            self.scratch.push((cell, Entry { id, pos, radius }));
        }

        // 2. Exclusive prefix sum: counts become start offsets.
        let mut sum = 0;
        for start in self.starts.as_mut_slice() {
            let count = *start;
            *start = sum;
            sum += count;
        }

        // 3. Place every entry at its cell's next free slot.
        self.cursors.clear();
        self.cursors.extend_from_slice(self.starts.as_slice());
        self.entries.clear();
        self.entries.resize(self.scratch.len(), Entry::default());
        for &(cell, entry) in &self.scratch {
            let slot = &mut self.cursors[cell];
            self.entries[*slot as usize] = entry;
            *slot += 1;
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
        let area = self.starts.cells_around(center, radius);
        for y in area.min.y..=area.max.y {
            // The cells of one row are contiguous in `entries`.
            let first = self.start_of(Cell { x: area.min.x, y });
            let last = self.end_of(Cell { x: area.max.x, y });
            for entry in &self.entries[first..last] {
                if (entry.pos - center).length_squared() <= r2 {
                    visit(entry);
                }
            }
        }
    }

    fn start_of(&self, cell: Cell) -> usize {
        *self.starts.get(cell) as usize
    }

    fn end_of(&self, cell: Cell) -> usize {
        let next = self.starts.index(cell) + 1;
        self.starts
            .as_slice()
            .get(next)
            .map_or(self.entries.len(), |&s| s as usize)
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
