//! Seeded randomness.
//!
//! The engine never uses true randomness. The authority holds a [`Seed`] and passes it in, and
//! each batch gets its own stream from [`DetRng::for_batch`], so re-running any batch's input
//! reproduces its outcome without replaying the streams of earlier batches.
//!
//! The generator is xoshiro256\*\* seeded through `SplitMix64`, written out here rather than taken
//! from a crate so that its output can never change under a dependency upgrade: old logs must
//! re-run to the same results.

use std::fmt;
use std::num::NonZeroU64;

use crate::id::BatchIndex;

/// The secret a game's randomness comes from.
///
/// The seed stays with the authority until the game ends
/// ([ADR 0006](../../../docs/adr/0006-game-log.md)), because players' browsers run the same
/// engine and a leaked seed would reveal the deal. So this type has no `Serialize` impl, can't be
/// stored in the log, state or a projection, and its `Debug` output is redacted.
#[derive(Clone, PartialEq, Eq)]
pub struct Seed([u64; 4]);

impl Seed {
    /// A seed from 32 bytes of real randomness, gathered by the authority.
    #[must_use]
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        let mut words = [0_u64; 4];
        for (word, chunk) in words.iter_mut().zip(bytes.as_chunks::<8>().0) {
            *word = u64::from_le_bytes(*chunk);
        }
        Self(words)
    }

    /// A seed expanded from one number. Convenient in tests; real games use
    /// [`Seed::from_bytes`].
    #[must_use]
    pub fn from_u64(value: u64) -> Self {
        let mut state = value;
        Self([
            splitmix64(&mut state),
            splitmix64(&mut state),
            splitmix64(&mut state),
            splitmix64(&mut state),
        ])
    }

    /// The seed's bytes, for the authority to store securely and publish after the game.
    #[must_use]
    pub fn to_bytes(&self) -> [u8; 32] {
        let mut out = [0_u8; 32];
        for (chunk, word) in out.as_chunks_mut::<8>().0.iter_mut().zip(self.0) {
            *chunk = word.to_le_bytes();
        }
        out
    }
}

impl fmt::Debug for Seed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Seed(<redacted>)")
    }
}

fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A deterministic random source for one batch.
#[derive(Clone)]
pub struct DetRng {
    s: [u64; 4],
}

impl fmt::Debug for DetRng {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DetRng(<redacted>)")
    }
}

impl DetRng {
    /// The stream for the batch at `index`.
    #[must_use]
    pub fn for_batch(seed: &Seed, index: BatchIndex) -> Self {
        let mut s = [0_u64; 4];
        for (i, (out, word)) in s.iter_mut().zip(seed.0).enumerate() {
            // Mix each seed word with the batch index and its position, so no two batches and no
            // two words share a starting state.
            let mut state =
                word ^ index.0.rotate_left(17) ^ (i as u64).wrapping_mul(0xA24B_AED4_963E_E407);
            *out = splitmix64(&mut state);
        }
        if s == [0; 4] {
            // xoshiro's one forbidden state. Practically unreachable, but cheap to rule out.
            s[0] = 1;
        }
        Self { s }
    }

    /// The next 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        let result = self.s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);
        result
    }

    /// A uniform number in `0..bound`, without modulo bias.
    pub fn below(&mut self, bound: NonZeroU64) -> u64 {
        let bound = bound.get();
        // Lemire's method: reject the few low products that would bias the result.
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let product = u128::from(self.next_u64()) * u128::from(bound);
            #[expect(
                clippy::cast_possible_truncation,
                reason = "keeping the low 64 bits is the point"
            )]
            let low = product as u64;
            if low >= threshold {
                return (product >> 64) as u64;
            }
        }
    }

    /// A uniformly chosen element of `items`, or `None` if it is empty.
    pub fn choose<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        let len = NonZeroU64::new(items.len() as u64)?;
        let index = usize::try_from(self.below(len)).ok()?;
        items.get(index)
    }

    /// Shuffles `items` in place (Fisher-Yates).
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let Some(bound) = NonZeroU64::new(i as u64 + 1) else {
                continue;
            };
            if let Ok(j) = usize::try_from(self.below(bound)) {
                items.swap(i, j);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streams_are_reproducible() {
        let seed = Seed::from_u64(7);
        let mut a = DetRng::for_batch(&seed, BatchIndex(3));
        let mut b = DetRng::for_batch(&seed, BatchIndex(3));
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn batches_and_seeds_get_different_streams() {
        let seed = Seed::from_u64(7);
        let first = DetRng::for_batch(&seed, BatchIndex(0)).next_u64();
        assert_ne!(first, DetRng::for_batch(&seed, BatchIndex(1)).next_u64());
        assert_ne!(
            first,
            DetRng::for_batch(&Seed::from_u64(8), BatchIndex(0)).next_u64()
        );
    }

    /// Pins the generator's output. If this changes, old logs no longer re-run to the same
    /// outcomes, which ADR 0006 relies on. Don't update these numbers to make it pass.
    #[test]
    fn output_is_stable_across_versions() {
        let mut rng = DetRng::for_batch(&Seed::from_u64(42), BatchIndex(0));
        let got: Vec<u64> = (0..3).map(|_| rng.next_u64()).collect();
        insta::assert_debug_snapshot!(got);
    }

    /// Pins what's drawn from a range, for the same reason. The large one is where numbers are drawn again most often.
    #[test]
    fn draws_are_stable_across_versions() {
        let mut rng = DetRng::for_batch(&Seed::from_u64(42), BatchIndex(0));
        let mut draw = |bound| rng.below(NonZeroU64::new(bound).unwrap());
        let small: Vec<u64> = (0..12).map(|_| draw(6)).collect();
        let large: Vec<u64> = (0..6).map(|_| draw((1 << 63) + 1)).collect();
        insta::assert_debug_snapshot!((small, large));
    }

    #[test]
    fn below_stays_in_range_and_covers_it() {
        let mut rng = DetRng::for_batch(&Seed::from_u64(1), BatchIndex(0));
        let bound = NonZeroU64::new(5).unwrap();
        let mut seen = [false; 5];
        for _ in 0..500 {
            let n = rng.below(bound);
            assert!(n < 5);
            seen[usize::try_from(n).unwrap()] = true;
        }
        assert!(seen.iter().all(|s| *s));
    }

    #[test]
    fn seed_round_trips_through_bytes_and_is_redacted() {
        let seed = Seed::from_u64(99);
        assert_eq!(Seed::from_bytes(seed.to_bytes()), seed);
        assert_eq!(format!("{seed:?}"), "Seed(<redacted>)");
    }

    #[test]
    fn shuffle_is_a_permutation() {
        let mut rng = DetRng::for_batch(&Seed::from_u64(3), BatchIndex(0));
        let mut items: Vec<u32> = (0..20).collect();
        rng.shuffle(&mut items);
        let mut sorted = items.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..20).collect::<Vec<_>>());
        assert_eq!(rng.choose::<u32>(&[]), None);
    }
}
