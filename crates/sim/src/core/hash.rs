//! FNV-1a (64-bit): a tiny hash that is identical on every platform.
//! Used for `state_hash`. Never use `std`'s `RandomState`-based hashers in the simulation.

const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;
const CANONICAL_NAN: u32 = 0x7fc0_0000;

#[derive(Clone, Copy, Debug)]
pub struct Fnv1a(u64);

impl Default for Fnv1a {
    fn default() -> Self {
        Fnv1a(OFFSET_BASIS)
    }
}

impl Fnv1a {
    pub fn bytes(&mut self, bytes: &[u8]) -> &mut Self {
        for &b in bytes {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(PRIME);
        }
        self
    }

    pub fn u8(&mut self, v: u8) -> &mut Self {
        self.bytes(&[v])
    }

    pub fn u16(&mut self, v: u16) -> &mut Self {
        self.bytes(&v.to_le_bytes())
    }

    pub fn u32(&mut self, v: u32) -> &mut Self {
        self.bytes(&v.to_le_bytes())
    }

    pub fn u64(&mut self, v: u64) -> &mut Self {
        self.bytes(&v.to_le_bytes())
    }

    /// Hashes the bit pattern. NaN payloads can differ between native and WASM, so every
    /// NaN hashes as one canonical value. (A NaN in the state is a bug in its own right;
    /// systems `debug_assert!` against it.)
    pub fn f32(&mut self, v: f32) -> &mut Self {
        let bits = if v.is_nan() {
            CANONICAL_NAN
        } else {
            v.to_bits()
        };
        self.u32(bits)
    }

    pub fn finish(&self) -> u64 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_reference_vectors() {
        // Reference values from the FNV specification.
        assert_eq!(Fnv1a::default().finish(), 0xcbf2_9ce4_8422_2325);
        assert_eq!(Fnv1a::default().bytes(b"a").finish(), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(
            Fnv1a::default().bytes(b"foobar").finish(),
            0x8594_4171_f739_67e8
        );
    }

    #[test]
    fn every_nan_hashes_the_same() {
        let quiet = f32::NAN;
        let other = f32::from_bits(0xffc0_1234);
        assert!(other.is_nan());
        assert_eq!(
            Fnv1a::default().f32(quiet).finish(),
            Fnv1a::default().f32(other).finish()
        );
        assert_ne!(
            Fnv1a::default().f32(0.0).finish(),
            Fnv1a::default().f32(-0.0).finish()
        );
    }
}
