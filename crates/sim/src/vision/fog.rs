//! Fog: one bit per sight cell, "this side sees it". Each side has the `current` grid
//! (what it sees) and the `next` one, filled over a vision period and then swapped in.

/// A bit per cell, row by row, in `u32` words (bit `i % 32` of word `i / 32`): the same
/// words the snapshot's fog section carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bits {
    width: u32,
    height: u32,
    words: Vec<u32>,
}

impl Bits {
    pub fn new(width: u32, height: u32) -> Bits {
        Bits {
            width,
            height,
            words: vec![0; (width * height).div_ceil(32) as usize],
        }
    }

    /// Sets the cell's bit; cells outside the grid are ignored.
    #[inline]
    pub fn set(&mut self, x: i32, y: i32) {
        if let Some(i) = self.index(x, y) {
            self.words[i / 32] |= 1 << (i % 32);
        }
    }

    pub fn get(&self, x: i32, y: i32) -> bool {
        self.index(x, y)
            .is_some_and(|i| self.words[i / 32] & (1 << (i % 32)) != 0)
    }

    /// ORs a run of cells into row `y`, from `x` on: bit `j % 64` of `run[j / 64]` is the
    /// cell `x + j`. The run must lie inside the row.
    #[inline]
    pub fn or_run(&mut self, x: u32, y: u32, run: &[u64]) {
        let start = (y * self.width + x) as usize;
        for (k, &word) in run.iter().enumerate() {
            if word == 0 {
                continue;
            }
            let at = start + k * 64;
            let (first, shift) = (at / 32, at % 32);
            let wide = u128::from(word) << shift;
            for (t, out) in self.words[first..].iter_mut().take(3).enumerate() {
                #[allow(clippy::cast_possible_truncation)] // one 32-bit part at a time
                let part = (wide >> (32 * t)) as u32;
                *out |= part;
            }
        }
    }

    pub fn clear(&mut self) {
        self.words.fill(0);
    }

    pub fn words(&self) -> &[u32] {
        &self.words
    }

    pub fn count(&self) -> u32 {
        self.words.iter().map(|w| w.count_ones()).sum()
    }

    #[allow(clippy::cast_sign_loss)] // a negative coordinate wraps to a huge one: outside
    #[inline]
    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = (x as u32, y as u32);
        (x < self.width && y < self.height).then(|| (y * self.width + x) as usize)
    }
}

/// One side's fog.
#[derive(Clone, Debug)]
pub struct Fog {
    pub current: Bits,
    pub next: Bits,
}

impl Fog {
    pub fn new(width: u32, height: u32) -> Fog {
        Fog {
            current: Bits::new(width, height),
            next: Bits::new(width, height),
        }
    }

    /// `next` becomes `current`, and a cleared grid becomes `next`.
    pub fn swap(&mut self) {
        std::mem::swap(&mut self.current, &mut self.next);
        self.next.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bits_set_and_get_inside_only() {
        let mut b = Bits::new(5, 7);
        assert_eq!(b.words().len(), 2);
        b.set(4, 6);
        b.set(0, 0);
        b.set(-1, 0);
        b.set(5, 0);
        assert!(b.get(4, 6) && b.get(0, 0));
        assert!(!b.get(1, 0) && !b.get(-1, 0));
        assert_eq!(b.count(), 2);
        assert_eq!(b.words()[1], 1 << (34 - 32));
    }

    #[test]
    fn or_run_sets_the_run_across_words() {
        let mut b = Bits::new(70, 3);
        let mut expected = Bits::new(70, 3);
        // Cells 3, 4, 35 and 69 of row 1: bits 73, 74, 105 and 139, over five words.
        let run = [1 | (1 << 1) | (1 << 32), 1 << 2];
        b.or_run(3, 1, &run);
        for x in [3, 4, 35, 69] {
            expected.set(x, 1);
        }
        assert_eq!(b, expected);
    }

    #[test]
    fn swap_moves_next_in_and_clears_it() {
        let mut f = Fog::new(3, 3);
        f.next.set(1, 1);
        f.swap();
        assert!(f.current.get(1, 1));
        assert_eq!(f.next.count(), 0);
        f.swap();
        assert_eq!(f.current.count(), 0);
    }
}
