//! Kernel parameters (the unit-converted values of the FFI `AcParams`).
//!
//! All host-side unit conversion (fixed-point >> 16, /100 width scaling,
//! downsample math, anchor clamping) stays in the C++ host layer
//! (contract §6.1); these are the values the legacy kernel consumed.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    /// `fabsf(raw) * resolution_scale`, always >= 0.
    pub shift_amount: f32,
    /// Sign of the raw shift: +1 / -1.
    pub direction: i32,
    /// Raw width parameter / 100.0.
    pub width: f32,
    /// 1..=1000 (the host rejects anything else, contract §2.1).
    pub num_slices: i32,
    /// Fixed-point / 65536 clamped to [0, in_width - 1].
    pub anchor_x: f32,
    /// Fixed-point / 65536 clamped to [0, in_height - 1].
    pub anchor_y: f32,
    /// Whole degrees: `(float)(u.ad.value >> 16)`.
    pub angle_deg: f32,
    /// 0..10000.
    pub seed: i32,
    /// `(float)in_data->output_origin_x`.
    pub origin_x: f32,
    /// `(float)in_data->output_origin_y`.
    pub origin_y: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamsError {
    /// `num_slices` outside 1..=1000. Unreachable through the AE host
    /// (ParamsSetup validation); rejected here as well (contract §2.1).
    InvalidSliceCount,
}

impl Params {
    pub fn validate(&self) -> Result<(), ParamsError> {
        if !(1..=1000).contains(&self.num_slices) {
            return Err(ParamsError::InvalidSliceCount);
        }
        Ok(())
    }
}
