// Bit-exact port of the legacy MultiSlicer render kernel (docs/spec/
// render-core-contract.md §6). Every float operation keeps the legacy C++
// evaluation order, width, and rounding; the golden tests in tests/golden.rs
// pin the output byte-for-byte against the legacy reference harness
// (ref/, verbatim extract of MultiSlicer.cpp @ c5bf994).
//
// Legacy constants (verbatim values from MultiSlicer.h, c5bf994 lines 57-125).

/// DEFAULT_FEATHER
pub const DEFAULT_FEATHER: f32 = 0.5;
/// FEATHER_SOFT_EDGE = 2.0 * DEFAULT_FEATHER (= 1.0f32)
pub const FEATHER_SOFT_EDGE: f32 = 2.0 * DEFAULT_FEATHER;
/// COVERAGE_THRESHOLD
pub const COVERAGE_THRESHOLD: f32 = 0.001;
/// SAMPLE_ROUND_OFFSET
pub const SAMPLE_ROUND_OFFSET: f32 = 0.5;
/// BINARY_SEARCH_THRESHOLD
pub const BINARY_SEARCH_THRESHOLD: i32 = 8;
/// PF_RAD_PER_DEGREE (AE_EffectCB.h): double literal — the legacy code
/// multiplies in f64 and rounds once on assignment to `float angleRad`.
/// The digits are kept verbatim from the SDK header (they round to the same
/// f64 as any truncation clippy would suggest).
#[allow(clippy::excessive_precision)]
pub const PF_RAD_PER_DEGREE: f64 = 0.01745329251994329576;
/// PF_MAX_CHAN16
pub const PF_MAX_CHAN16: f32 = 32768.0;
/// PF_MAX_CHAN8
pub const PF_MAX_CHAN8: f32 = 255.0;

// RNG algorithm constants (legacy GetRandomValue).
pub const RANDOM_HASH_MULT1: i32 = 1099087;
/// Literal is unsigned in C (2654435761u); wrapping i32 multiplication of
/// the same bit pattern keeps the identical low 32 bits.
pub const RANDOM_HASH_MULT2: u32 = 2654435761;
pub const RANDOM_HASH_MASK: i32 = 0x7FFF_FFFF;
// Verbatim legacy literal (12.9898f in MultiSlicer.h).
pub const RANDOM_SINE_MULT: f32 = 12.9898;
// Verbatim legacy literal (43758.5453f in MultiSlicer.h).
#[allow(clippy::excessive_precision)]
pub const RANDOM_SINE_ADD: f32 = 43758.5453;
pub const RANDOM_ROUND_THRESHOLD: f32 = 0.5;

// Division-point constants.
pub const DIV_BASE_RANDOM_INDEX1: i32 = 3779;
pub const DIV_BASE_RANDOM_INDEX2: i32 = 2971;
pub const DIV_RANDOM_THRESHOLD_1: f32 = 0.7;
pub const DIV_RANDOM_THRESHOLD_2: f32 = 0.3;
pub const DIV_RANDOM_FACTOR_LOW: f32 = 0.2;
pub const DIV_RANDOM_FACTOR_HIGH: f32 = 1.0;
pub const DIV_RANDOM_FACTOR_MAX: f32 = 0.8;
pub const DIV_MIN_SPACING_RATIO: f32 = 0.05;
pub const DIV_RANGE_CHECK_THRESHOLD: f32 = 0.001;

// Segment seed derivation constants.
pub const DIR_SEED_MULT: i32 = 17;
pub const DIR_SEED_OFFSET: i32 = 31;
pub const FACTOR_SEED_MULT: i32 = 23;
pub const FACTOR_SEED_OFFSET: i32 = 41;
pub const MAX_RANDOM_SHIFT_FACTOR: f32 = 1.5;

// Search constants (baseline offset in CalculateDivisionPoints).
pub const SEARCH_HASH_BASE1: i32 = 12345;
pub const SEARCH_LENGTH_MARGIN: f32 = 0.1;

pub mod buffer;
pub mod division;
pub mod kernel;
pub mod params;
pub mod rng;
pub mod search;
pub mod segments;

pub use buffer::{InBuffer, OutBuffer};
pub use kernel::{render_frame, Depth, KernelError};
pub use params::{Params, ParamsError};
