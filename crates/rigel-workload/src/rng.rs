//! The committed pseudo-random sequence.
//!
//! **Why this is written out rather than taken from a crate.** The same
//! dimensions must produce the same bytes, for ever: that is what lets a
//! digest manifest stand in for several hundred megabytes of workload, and what
//! makes drift visible. The `rand` crate's generators are explicitly *not* a
//! stability guarantee — its own documentation reserves the right to change the
//! algorithm behind `StdRng` — so a workload generated against it could change
//! under a routine `cargo update` with no edit anywhere in this repository.
//! Fourteen lines of SplitMix64, committed here, cannot.
//!
//! SplitMix64 is Vigna's, as published with `java.util.SplittableRandom`: a
//! 64-bit additive counter through a fixed finalising mix. It is not
//! cryptographic and does not need to be — nothing here is a secret, and what
//! is wanted is a sequence that is the same next year.

/// The default seed, `"RIGEL2D!"` read as big-endian ASCII.
///
/// A workload states its own seed in [`crate::Dimensions`]; this is the value
/// every declaration uses unless it has a reason not to, so that two workloads
/// differ because their dimensions differ.
pub const DEFAULT_SEED: u64 = 0x5249_4745_4C32_4421;

/// SplitMix64.
#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng { state: seed }
    }

    /// The next 64 bits.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A value in `0..bound`, by Lemire's multiply-shift.
    ///
    /// Unbiased rejection is deliberately **not** used: it would make the
    /// number of draws depend on the values drawn, which is still
    /// deterministic but far harder to reason about when a dimension moves.
    /// The residual bias is on the order of `bound / 2^64` and nothing here
    /// measures a distribution finely enough to see it.
    pub fn below(&mut self, bound: u64) -> u64 {
        assert!(bound > 0, "a bound of zero has no values below it");
        ((u128::from(self.next_u64()) * u128::from(bound)) >> 64) as u64
    }

    /// A value in `low..=high`.
    pub fn between(&mut self, low: u64, high: u64) -> u64 {
        assert!(low <= high, "an empty range has no values in it");
        low + self.below(high - low + 1)
    }

    /// A value in `0.0..1.0`, from the top 53 bits.
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    /// A value in `low..=high`, rounded to three decimal places.
    ///
    /// **Rounded deliberately.** `docs/format.md` marks the textual spelling of
    /// a number `[open]`, so a value with seventeen significant digits would
    /// make this generator's output depend on a formatter nobody has specified.
    /// Three places is well inside what the ranges here mean and spells the
    /// same way under every writer.
    pub fn real(&mut self, low: f64, high: f64) -> f64 {
        let raw = low + self.unit() * (high - low);
        // Clamped after rounding, not before: rounding can carry a value up to
        // half a thousandth past `high`, which is enough to put a keyframe
        // outside its parameter's declared range and fail validation.
        ((raw * 1000.0).round() / 1000.0).clamp(low, high)
    }
}
