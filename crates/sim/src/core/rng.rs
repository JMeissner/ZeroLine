//! The simulation's only source of randomness: PCG32 (XSH-RR, 64-bit state).
//!
//! Hand-written (it's short) so that its output is fixed by the reference implementation
//! and no crate update can ever change a replay.

use crate::core::math::{Scalar, TAU};

const MULTIPLIER: u64 = 6_364_136_223_846_793_005;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rng {
    state: u64,
    inc: u64,
}

impl Rng {
    /// Seeds the generator. Different `stream`s give independent sequences for the same seed.
    pub fn new(seed: u64, stream: u64) -> Rng {
        let mut rng = Rng {
            state: 0,
            inc: (stream << 1) | 1,
        };
        rng.next_u32();
        rng.state = rng.state.wrapping_add(seed);
        rng.next_u32();
        rng
    }

    #[allow(clippy::cast_possible_truncation)] // truncation is the algorithm
    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(MULTIPLIER).wrapping_add(self.inc);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rot = (old >> 59) as u32;
        xorshifted.rotate_right(rot)
    }

    /// Uniform in `[0, 1)`, from the top 24 bits (exactly representable in f32).
    #[allow(clippy::cast_precision_loss)] // 24 bits fit an f32 mantissa exactly
    pub fn next_f32(&mut self) -> Scalar {
        (self.next_u32() >> 8) as Scalar * (1.0 / 16_777_216.0)
    }

    /// Uniform in `[lo, hi)`.
    pub fn range_f32(&mut self, lo: Scalar, hi: Scalar) -> Scalar {
        lo + (hi - lo) * self.next_f32()
    }

    /// Uniform in `0..n`, without modulo bias (Lemire's method). `n` must be > 0.
    #[allow(clippy::cast_possible_truncation)]
    pub fn below(&mut self, n: u32) -> u32 {
        assert!(n > 0, "Rng::below(0)");
        let mut m = u64::from(self.next_u32()) * u64::from(n);
        if (m as u32) < n {
            let threshold = n.wrapping_neg() % n;
            while (m as u32) < threshold {
                m = u64::from(self.next_u32()) * u64::from(n);
            }
        }
        (m >> 32) as u32
    }

    /// True with probability `p`.
    pub fn chance(&mut self, p: Scalar) -> bool {
        self.next_f32() < p
    }

    /// A uniformly random angle in `[0, τ)`.
    pub fn angle(&mut self) -> Scalar {
        self.next_f32() * TAU
    }

    /// The full internal state, for `state_hash`.
    pub fn fingerprint(&self) -> (u64, u64) {
        (self.state, self.inc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_pcg32_reference_output() {
        // From pcg32-demo in the PCG reference implementation (seed 42, stream 54).
        let mut rng = Rng::new(42, 54);
        let expected = [
            0xa15c_02b7,
            0x7b47_f409,
            0xba1d_3330,
            0x83d2_f293,
            0xbfa4_784b,
            0xcbed_606e,
        ];
        for value in expected {
            assert_eq!(rng.next_u32(), value);
        }
    }

    #[test]
    fn floats_stay_in_range() {
        let mut rng = Rng::new(1, 1);
        for _ in 0..10_000 {
            let f = rng.next_f32();
            assert!((0.0..1.0).contains(&f));
            let r = rng.range_f32(-2.0, 3.0);
            assert!((-2.0..3.0).contains(&r));
            assert!((0.0..TAU).contains(&rng.angle()));
        }
    }

    #[test]
    fn below_stays_in_range_and_covers_it() {
        let mut rng = Rng::new(7, 3);
        let mut seen = [0u32; 7];
        for _ in 0..7_000 {
            let v = rng.below(7);
            seen[v as usize] += 1;
        }
        // Coarse uniformity: each bucket within ±20% of 1,000.
        assert!(seen.iter().all(|&n| (800..1200).contains(&n)), "{seen:?}");
    }

    #[test]
    fn chance_matches_probability_roughly() {
        let mut rng = Rng::new(9, 9);
        let hits = (0..10_000).filter(|_| rng.chance(0.25)).count();
        assert!((2_300..2_700).contains(&hits), "{hits}");
    }

    #[test]
    fn streams_are_independent() {
        let a: Vec<u32> = {
            let mut r = Rng::new(42, 1);
            (0..8).map(|_| r.next_u32()).collect()
        };
        let b: Vec<u32> = {
            let mut r = Rng::new(42, 2);
            (0..8).map(|_| r.next_u32()).collect()
        };
        assert_ne!(a, b);
    }
}
