//! Deterministic legacy RNG (MultiSlicer GetRandomValue, bit-exact).
//!
//! Contract §6.2: stateless pure function, identical across threads and
//! frames for the same seed.

use crate::{
    RANDOM_HASH_MASK, RANDOM_HASH_MULT1, RANDOM_HASH_MULT2, RANDOM_SINE_ADD, RANDOM_SINE_MULT,
};

/// Legacy `GetRandomValue(seed, index)` → pseudo-random value in [0, 1).
///
/// Bit-exact port (verified against the C reference harness over seeds
/// 0..=100 × indices 0..=2048 in tests/golden.rs):
///
/// * `seed * 1099087` — int32 two's-complement wraparound,
/// * `index * 2654435761u` — index converted to unsigned, uint32 wraparound,
/// * sum in uint32, masked to 31 non-negative bits (the low-31-bit result
///   is independent of the integer width used on the host),
/// * `(float)hash / (float)0x7FFFFFFF`, then
///   `fabsf(sinf(result * 12.9898f) * 43758.5453f)` and
///   `result - floorf(result)`.
pub fn get_random_value(seed: i32, index: i32) -> f32 {
    let hash: i32 = seed
        .wrapping_mul(RANDOM_HASH_MULT1)
        .wrapping_add(index.wrapping_mul(RANDOM_HASH_MULT2 as i32))
        & RANDOM_HASH_MASK;
    let mut result = (hash as f32) / (RANDOM_HASH_MASK as f32);
    // fabsf(sinf(result * 12.9898f) * 43758.5453f)
    result = (result * RANDOM_SINE_MULT).sin().abs() * RANDOM_SINE_ADD;
    // result - floorf(result), mapping into [0, 1)
    result - result.floor()
}
