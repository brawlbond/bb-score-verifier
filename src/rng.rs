//! Deterministic PRNG for game seed expansion.
//!
//! Implements Xoshiro256** — a fast, high-quality 64-bit PRNG suitable for
//! deterministic game simulation. The same seed always produces the same sequence,
//! which is required for server-side replay verification.
//!
//! Reference: Prun — Sebastiano Vigna, Università di Milano

/// Xoshiro256** pseudo-random number generator.
///
/// All game randomness (enemy positions, timing windows, etc.) must be derived
/// from this generator initialized with the round seed so the server can replay
/// identically.
#[derive(Debug, Clone)]
pub struct Xoshiro256StarStar {
    s: [u64; 4],
}

/// splitmix64 hash — used to expand a single `u64` seed into a full 256-bit state.
///
/// Reference: splitmix64 by Sebastiano Vigna (public domain)
fn splitmix64(x: &mut u64) -> u64 {
    *x = x.wrapping_add(0x9e3779b97f4a7c15);
    let mut z = *x;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

impl Xoshiro256StarStar {
    /// Creates a new `Xoshiro256StarStar` generator from a 64-bit seed.
    ///
    /// Uses splitmix64 to expand the seed into the full 256-bit internal state,
    /// ensuring that even seed value `0` produces a valid non-zero state.
    pub fn from_seed(seed: u64) -> Self {
        let mut x = seed;
        let s0 = splitmix64(&mut x);
        let s1 = splitmix64(&mut x);
        let s2 = splitmix64(&mut x);
        let s3 = splitmix64(&mut x);
        Self { s: [s0, s1, s2, s3] }
    }

    /// Creates a `Xoshiro256StarStar` generator from 32 raw seed bytes.
    ///
    /// Initialises each of the four 64-bit state words from non-overlapping 8-byte
    /// slices, preserving the full 256-bit seed entropy (2^256 effective seed space).
    pub fn from_seed_bytes(bytes: &[u8; 32]) -> Self {
        let s0 = u64::from_le_bytes(bytes[0..8].try_into().unwrap());
        let s1 = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
        let s2 = u64::from_le_bytes(bytes[16..24].try_into().unwrap());
        let s3 = u64::from_le_bytes(bytes[24..32].try_into().unwrap());
        // xoshiro256** requires at least one non-zero word.
        if (s0 | s1 | s2 | s3) == 0 {
            return Self { s: [1, 0, 0, 0] };
        }
        Self { s: [s0, s1, s2, s3] }
    }

    /// Advances the generator state and returns the next raw `u64`.
    pub fn next_u64(&mut self) -> u64 {
        let result = rotl(self.s[1].wrapping_mul(5), 7).wrapping_mul(9);
        let t = self.s[1] << 17;

        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];

        self.s[2] ^= t;
        self.s[3] = rotl(self.s[3], 45);

        result
    }

    /// Returns a uniformly distributed `f64` in `[0, 1)`.
    pub fn next_f64(&mut self) -> f64 {
        // Use upper 53 bits for the mantissa.
        let bits = self.next_u64() >> 11;
        bits as f64 * (1.0_f64 / (1u64 << 53) as f64)
    }

    /// Returns a uniformly distributed `i64` in the range `[lo, hi)`.
    ///
    /// Uses rejection sampling to eliminate modulo bias, ensuring every value in
    /// `[lo, hi)` is equally likely regardless of whether `range` divides `u64::MAX`.
    ///
    /// # Panics
    /// Panics in debug mode if `lo >= hi`.
    pub fn next_range(&mut self, lo: i64, hi: i64) -> i64 {
        debug_assert!(lo < hi, "next_range: lo must be less than hi");
        let range = (hi - lo) as u64;
        // Compute the smallest multiple of `range` that fits in u64 (the bias threshold).
        // Values below `threshold` are biased; rejection sampling discards them.
        let threshold = range.wrapping_neg() % range;
        loop {
            let r = self.next_u64();
            if r >= threshold {
                return lo + (r % range) as i64;
            }
        }
    }
}

#[inline(always)]
fn rotl(x: u64, k: u32) -> u64 {
    x.rotate_left(k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_sequence() {
        let mut rng1 = Xoshiro256StarStar::from_seed(42);
        let mut rng2 = Xoshiro256StarStar::from_seed(42);
        for _ in 0..100 {
            assert_eq!(rng1.next_u64(), rng2.next_u64());
        }
    }

    #[test]
    fn different_seeds_differ() {
        let mut rng1 = Xoshiro256StarStar::from_seed(1);
        let mut rng2 = Xoshiro256StarStar::from_seed(2);
        // At least one value should differ in 10 draws.
        let vals1: Vec<u64> = (0..10).map(|_| rng1.next_u64()).collect();
        let vals2: Vec<u64> = (0..10).map(|_| rng2.next_u64()).collect();
        assert_ne!(vals1, vals2);
    }

    #[test]
    fn next_f64_in_range() {
        let mut rng = Xoshiro256StarStar::from_seed(123);
        for _ in 0..1000 {
            let v = rng.next_f64();
            assert!(v >= 0.0 && v < 1.0);
        }
    }

    #[test]
    fn next_range_bounds() {
        let mut rng = Xoshiro256StarStar::from_seed(7);
        for _ in 0..1000 {
            let v = rng.next_range(10, 20);
            assert!(v >= 10 && v < 20);
        }
    }
}
