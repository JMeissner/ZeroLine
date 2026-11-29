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
