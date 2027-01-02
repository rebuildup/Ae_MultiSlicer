//! Slice segments (legacy `InitializeSliceSegments`, bit-exact) plus the
//! per-frame precomputed constants used by the pixel kernel.
//!
//! The precomputed fields (`vs_m_f`, `ve_p_f`, `vs_p_f`, `ve_m_f`,
//! `offset_pixels`) are the exact same single float operations the legacy
//! template evaluated per pixel (`seg.visibleStart - feather` etc. and
//! `shiftAmount * shiftRandomFactor * shiftDirection`), hoisted out of the
//! inner loop. Same operands, same order, same rounding — bit-exact, just
//! computed once per frame instead of once per pixel.

use crate::rng::get_random_value;
use crate::{
    DEFAULT_FEATHER, DIR_SEED_MULT, DIR_SEED_OFFSET, FACTOR_SEED_MULT, FACTOR_SEED_OFFSET,
    MAX_RANDOM_SHIFT_FACTOR,
};

/// Legacy `SliceSegment` (values as the legacy struct stored them).
#[derive(Clone, Copy, Debug)]
pub struct SliceSegment {
    pub slice_start: f32,
    pub slice_end: f32,
    pub visible_start: f32,
    pub visible_end: f32,
    pub shift_direction: f32,
    pub shift_random_factor: f32,
}

/// Per-frame precomputed view of a segment for the pixel kernel.
#[derive(Clone, Copy, Debug)]
pub struct SegmentRow {
    pub slice_start: f32,
    pub slice_end: f32,
    /// visible_start - DEFAULT_FEATHER
    pub vs_m_f: f32,
    /// visible_end + DEFAULT_FEATHER
    pub ve_p_f: f32,
    /// visible_start + DEFAULT_FEATHER
    pub vs_p_f: f32,
    /// visible_end - DEFAULT_FEATHER
    pub ve_m_f: f32,
    /// shift_amount * shift_random_factor * shift_direction (legacy order)
    pub offset_pixels: f32,
    /// Kernel-side hoist of `shift_dir_x * offset_pixels`
    /// (`-angle_sin * offset_pixels`): the identical single product the
    /// legacy template evaluated per contribution, filled in once per
    /// frame by `kernel::render_frame`.
    pub offset_dx: f32,
    /// Kernel-side hoist of `shift_dir_y * offset_pixels`
    /// (`angle_cos * offset_pixels`), see `offset_dx`.
    pub offset_dy: f32,
}

/// Legacy `InitializeSliceSegments`: fills `segments` (len = num_slices).
pub fn initialize_slice_segments(
    seed: i32,
    num_slices: i32,
    width: f32,
    shift_direction: f32,
    div_points: &[f32],
    segments: &mut [SliceSegment],
) {
    debug_assert_eq!(segments.len(), num_slices as usize);
    for i in 0..num_slices {
        let segment = &mut segments[i as usize];

        segment.slice_start = div_points[i as usize];
        segment.slice_end = div_points[(i + 1) as usize];
        let slice_width = segment.slice_end - segment.slice_start;
        let slice_center = segment.slice_start + (slice_width * 0.5);

        let half_visible = if 0.0 > slice_width * width * 0.5 {
            0.0
        } else {
            slice_width * width * 0.5
        };
        segment.visible_start = slice_center - half_visible;
        segment.visible_end = slice_center + half_visible;

        let dir_seed = (seed
            .wrapping_mul(DIR_SEED_MULT)
            .wrapping_add(i.wrapping_mul(DIR_SEED_OFFSET)))
            & 0x7FFF;
        let factor_seed = (seed
            .wrapping_mul(FACTOR_SEED_MULT)
            .wrapping_add(i.wrapping_mul(FACTOR_SEED_OFFSET)))
            & 0x7FFF;
        let random_dir: f32 = if get_random_value(dir_seed, 0) > 0.5 {
            1.0
        } else {
            -1.0
        };
        let random_shift_factor =
            DEFAULT_FEATHER + get_random_value(factor_seed, 0) * MAX_RANDOM_SHIFT_FACTOR;

        segment.shift_direction = shift_direction * random_dir;
        segment.shift_random_factor = random_shift_factor;
    }
}

/// Hoists the per-pixel constant expressions of the legacy template into
/// per-frame values (see the module docs for the bit-exactness argument).
pub fn precompute_segment_rows(segments: &[SliceSegment], shift_amount: f32) -> Vec<SegmentRow> {
    segments
        .iter()
        .map(|seg| {
            // `seg.shiftDirection` in the legacy template is already the
            // product `globalDirection * randomDir` (InitializeSliceSegments)
            // and `offsetPixels = shiftAmount * factor * shiftDirection`
            // evaluates as `(shiftAmount * factor) * shiftDirection`.
            let offset_pixels = (shift_amount * seg.shift_random_factor) * seg.shift_direction;
            SegmentRow {
                slice_start: seg.slice_start,
                slice_end: seg.slice_end,
                vs_m_f: seg.visible_start - DEFAULT_FEATHER,
                ve_p_f: seg.visible_end + DEFAULT_FEATHER,
                vs_p_f: seg.visible_start + DEFAULT_FEATHER,
                ve_m_f: seg.visible_end - DEFAULT_FEATHER,
                offset_pixels,
                // overwritten by `kernel::render_frame` (per-frame hoist);
                // zeroed here so the struct is fully initialized
                offset_dx: 0.0,
                offset_dy: 0.0,
            }
        })
        .collect()
}

impl SliceSegment {
    /// Zeroed placeholder; every field is overwritten by
    /// `initialize_slice_segments`.
    pub fn zeroed() -> Self {
        SliceSegment {
            slice_start: 0.0,
            slice_end: 0.0,
            visible_start: 0.0,
            visible_end: 0.0,
            shift_direction: 0.0,
            shift_random_factor: 0.0,
        }
    }
}
