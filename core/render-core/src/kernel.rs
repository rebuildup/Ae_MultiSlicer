//! Frame kernel: bit-exact port of the legacy `Render` pixel path
//! (`ProcessMultiSliceT` + iterate callbacks, contract §6.5).
//!
//! Structure per frame (identical to the legacy orchestration):
//! division table → segment initialization → per-pixel inverse mapping,
//! slice lookup, accumulation over `{idx, idx-1, idx+1}`, nearest-neighbor
//! sampling. No state survives a call: the function is a pure map over its
//! arguments and safe to call concurrently from any number of threads.

use crate::buffer::{InBuffer, OutBuffer};
use crate::division::calculate_division_points;
use crate::params::{Params, ParamsError};
use crate::search::find_slice_index;
use crate::segments::{
    initialize_slice_segments, precompute_segment_rows, SegmentRow, SliceSegment,
};
use crate::{
    COVERAGE_THRESHOLD, FEATHER_SOFT_EDGE, PF_MAX_CHAN16, PF_MAX_CHAN8, PF_RAD_PER_DEGREE,
    SAMPLE_ROUND_OFFSET,
};

/// Supported depths (contract §3). The AE host only ever supplies 8/16;
/// 32 exists for the common cross-product ABI and is an extension
/// (contract §6.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    B8,
    B16,
    B32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KernelError {
    /// input and output depths differ
    DepthMismatch,
    /// invalid parameters (see `ParamsError`)
    InvalidParams(ParamsError),
}

// --- pixel types (AE SDK struct field order: alpha, red, green, blue) ---

#[repr(C)]
#[derive(Clone, Copy)]
struct P8 {
    alpha: u8,
    red: u8,
    green: u8,
    blue: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct P16 {
    alpha: u16,
    red: u16,
    green: u16,
    blue: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct P32 {
    alpha: f32,
    red: f32,
    green: f32,
    blue: f32,
}

/// Per-depth pixel abstraction mirroring the legacy template parameters
/// (`PixelType`, `ChannelType`, `MaxChannel`, `SampleFunc`).
trait PixelT: Copy {
    fn zero() -> Self;
    /// `(float)p.alpha`
    fn alpha_f32(self) -> f32;
    /// `p.alpha > 0`
    fn opaque_gt0(self) -> bool;
    /// `out->alpha = CLAMP(accumA (+ 0.5f), 0, maxC)`; RGB copied as-is.
    /// Depth 32 uses the extension semantics (contract §6.6: no rounding).
    fn finalize(accum_a: f32, best: Self) -> Self;
    fn sample(buf: &InBuffer, src_x: f32, src_y: f32) -> Self;
    /// Store into an output buffer pixel slot.
    ///
    /// # Safety
    /// `off` must be a valid pixel offset within `data`
    /// (`off + size_of::<Self>() <= data.len()` and within the row).
    unsafe fn store(self, data: &mut [u8], off: usize);
}

impl PixelT for P8 {
    #[inline]
    fn zero() -> Self {
        P8 {
            alpha: 0,
            red: 0,
            green: 0,
            blue: 0,
        }
    }
    #[inline]
    fn alpha_f32(self) -> f32 {
        self.alpha as f32
    }
    #[inline]
    fn opaque_gt0(self) -> bool {
        self.alpha > 0
    }
    #[inline]
    fn finalize(accum_a: f32, best: Self) -> Self {
        // static_cast<A_u_char>(CLAMP(accumA + 0.5f, 0.0f, 255.0f)):
        // the value is clamped first, so the truncating cast and Rust's
        // saturating cast agree on every reachable input.
        P8 {
            alpha: (accum_a + 0.5).clamp(0.0, PF_MAX_CHAN8) as u8,
            red: best.red,
            green: best.green,
            blue: best.blue,
        }
    }
    #[inline]
    fn sample(buf: &InBuffer, src_x: f32, src_y: f32) -> Self {
        sample_nearest(buf, src_x, src_y).map_or(Self::zero(), |off| {
            // SAFETY: sample_nearest validated the offset against the
            // buffer geometry, so it points at a full P8 pixel.
            unsafe { read_pixel(buf, off) }
        })
    }
    #[inline]
    unsafe fn store(self, data: &mut [u8], off: usize) {
        // SAFETY: caller guarantees the offset is a valid pixel slot.
        unsafe {
            data.as_mut_ptr()
                .add(off)
                .cast::<P8>()
                .write_unaligned(self)
        };
    }
}

impl PixelT for P16 {
    #[inline]
    fn zero() -> Self {
        P16 {
            alpha: 0,
            red: 0,
            green: 0,
            blue: 0,
        }
    }
    #[inline]
    fn alpha_f32(self) -> f32 {
        self.alpha as f32
    }
    #[inline]
    fn opaque_gt0(self) -> bool {
        self.alpha > 0
    }
    #[inline]
    fn finalize(accum_a: f32, best: Self) -> Self {
        P16 {
            alpha: (accum_a + 0.5).clamp(0.0, PF_MAX_CHAN16) as u16,
            red: best.red,
            green: best.green,
            blue: best.blue,
        }
    }
    #[inline]
    fn sample(buf: &InBuffer, src_x: f32, src_y: f32) -> Self {
        sample_nearest(buf, src_x, src_y).map_or(Self::zero(), |off| {
            // SAFETY: offset validated by sample_nearest against geometry.
            unsafe { read_pixel(buf, off) }
        })
    }
    #[inline]
    unsafe fn store(self, data: &mut [u8], off: usize) {
        // SAFETY: caller guarantees the offset is a valid pixel slot.
        unsafe {
            data.as_mut_ptr()
                .add(off)
                .cast::<P16>()
                .write_unaligned(self)
        };
    }
}

impl PixelT for P32 {
    #[inline]
    fn zero() -> Self {
        P32 {
            alpha: 0.0,
            red: 0.0,
            green: 0.0,
            blue: 0.0,
        }
    }
    #[inline]
    fn alpha_f32(self) -> f32 {
        self.alpha
    }
    #[inline]
    fn opaque_gt0(self) -> bool {
        self.alpha > 0.0
    }
    #[inline]
    fn finalize(accum_a: f32, best: Self) -> Self {
        // Depth-32 extension (contract §6.6): alpha = CLAMP(accumA, 0, 1),
        // no integer rounding bias.
        P32 {
            alpha: accum_a.clamp(0.0, 1.0),
            red: best.red,
            green: best.green,
            blue: best.blue,
        }
    }
    #[inline]
    fn sample(buf: &InBuffer, src_x: f32, src_y: f32) -> Self {
        sample_nearest(buf, src_x, src_y).map_or(Self::zero(), |off| {
            // SAFETY: offset validated by sample_nearest against geometry.
            unsafe { read_pixel(buf, off) }
        })
    }
    #[inline]
    unsafe fn store(self, data: &mut [u8], off: usize) {
        // SAFETY: caller guarantees the offset is a valid pixel slot.
        unsafe {
            data.as_mut_ptr()
                .add(off)
                .cast::<P32>()
                .write_unaligned(self)
        };
    }
}

/// Nearest-neighbor coordinate → byte offset, mirroring the legacy
/// `SampleSourcePixel*`: `A_long x = (A_long)(srcX + 0.5f)` (truncation; the
/// saturating Rust cast agrees on all in-range values), then the layer
/// bounds check. Out-of-bounds → `None` (transparent zero pixel).
#[inline]
fn sample_nearest(buf: &InBuffer, src_x: f32, src_y: f32) -> Option<usize> {
    let x = (src_x + SAMPLE_ROUND_OFFSET) as i64;
    let y = (src_y + SAMPLE_ROUND_OFFSET) as i64;
    if x < 0 || x >= buf.width as i64 || y < 0 || y >= buf.height as i64 {
        return None;
    }
    Some(y as usize * buf.row_bytes + x as usize * buf.depth.pixel_size())
}

/// # Safety
/// `off` must be within `buf.data` for one pixel of `buf.depth`.
#[inline]
unsafe fn read_pixel<P: PixelT>(buf: &InBuffer, off: usize) -> P {
    // SAFETY: the offset is geometry-validated (sample_nearest) or computed
    // from a validated in-bounds pixel index.
    unsafe { buf.data.as_ptr().add(off).cast::<P>().read_unaligned() }
}

// --- per-frame context -------------------------------------------------------

struct FrameCtx {
    center_x: f32,
    center_y: f32,
    angle_cos: f32,
    angle_sin: f32,
    shift_dir_x: f32,
    shift_dir_y: f32,
    origin_x: f32,
    origin_y: f32,
}

/// Accumulation state of one output pixel (the legacy locals of
/// `ProcessMultiSliceT`).
struct Acc<P: PixelT> {
    accum_a: f32,
    best: P,
    max_coverage: f32,
}

impl<P: PixelT> Acc<P> {
    /// One slice contribution, mirroring the legacy `accumulateSlice` lambda.
    #[allow(clippy::too_many_arguments)]
    fn accumulate(
        &mut self,
        ctx: &FrameCtx,
        rows: &[SegmentRow],
        slice_idx: i64,
        slice_x: f32,
        world_x: f32,
        world_y: f32,
        input: &InBuffer,
    ) {
        if slice_idx < 0 || slice_idx >= rows.len() as i64 {
            return;
        }
        let seg = &rows[slice_idx as usize];

        let mut coverage = 1.0f32;

        if slice_x < seg.vs_m_f || slice_x > seg.ve_p_f {
            return; // outside the feathered region
        } else if slice_x < seg.vs_p_f {
            coverage = (slice_x - seg.vs_m_f) / FEATHER_SOFT_EDGE;
        } else if slice_x > seg.ve_m_f {
            coverage = (seg.ve_p_f - slice_x) / FEATHER_SOFT_EDGE;
        }

        if coverage <= COVERAGE_THRESHOLD {
            return;
        }

        // ComputeShiftedSourceCoords (offset_pixels precomputed bit-exact,
        // see segments.rs module docs)
        let src_x = world_x + ctx.shift_dir_x * seg.offset_pixels;
        let src_y = world_y + ctx.shift_dir_y * seg.offset_pixels;
        let p = P::sample(input, src_x, src_y);

        // accumulate alpha
        self.accum_a += p.alpha_f32() * coverage;

        // best-RGB selection: opaque pixels win, then highest coverage.
        // Kept as the legacy two-branch form (identical bodies, different
        // conditions) for a line-by-line mapping to the C++ lambda.
        let current_is_opaque = p.opaque_gt0();
        let best_is_opaque = self.best.opaque_gt0();
        #[allow(clippy::if_same_then_else)]
        if current_is_opaque && !best_is_opaque {
            self.max_coverage = coverage;
            self.best = p;
        } else if current_is_opaque == best_is_opaque && coverage > self.max_coverage {
            self.max_coverage = coverage;
            self.best = p;
        }
    }
}

/// Renders one frame: `input` layer geometry sampled through the slice map
/// into `output` (which may be larger, shifted by the FrameSetup origin).
///
/// Pure: no global state, no allocation retained between calls. The same
/// arguments always produce the same bytes, on any thread.
pub fn render_frame(
    params: &Params,
    input: &InBuffer,
    output: &mut OutBuffer,
) -> Result<(), KernelError> {
    if input.depth != output.depth {
        return Err(KernelError::DepthMismatch);
    }
    params.validate().map_err(KernelError::InvalidParams)?;

    // --- legacy Render() context math (contract §6.1 / §6.5) ---------------
    let n = params.num_slices;
    let shift_direction: f32 = if params.direction >= 0 { 1.0 } else { -1.0 };

    // anchor clamp (host duty; repeated here as defense in depth — the
    // value is idempotent for already-clamped inputs)
    let center_x = params
        .anchor_x
        .clamp(0.0, (input.width as i64 - 1).max(0) as f32);
    let center_y = params
        .anchor_y
        .clamp(0.0, (input.height as i64 - 1).max(0) as f32);

    // angleRad = (float)deg * 0.01745329251994329576 (double literal)
    let angle_rad = (params.angle_deg as f64 * PF_RAD_PER_DEGREE) as f32;
    let angle_cos = angle_rad.cos();
    let angle_sin = angle_rad.sin();

    // sliceLength = 2 * sqrt(w^2 + h^2) over the LAYER geometry
    let slice_length = 2.0f32
        * ((input.width as i64 * input.width as i64 + input.height as i64 * input.height as i64)
            as f32)
            .sqrt();

    // division table + segments, built once per frame and reused for every
    // pixel (same reuse profile as the legacy per-frame allocation)
    let mut div_points = vec![0.0f32; n as usize + 1];
    calculate_division_points(params.seed, n, slice_length, &mut div_points);
    let mut segments = vec![SliceSegment::zeroed(); n as usize];
    initialize_slice_segments(
        params.seed,
        n,
        params.width,
        shift_direction,
        &div_points,
        &mut segments,
    );
    let rows = precompute_segment_rows(&segments, params.shift_amount);

    let ctx = FrameCtx {
        center_x,
        center_y,
        angle_cos,
        angle_sin,
        shift_dir_x: -angle_sin,
        shift_dir_y: angle_cos,
        origin_x: params.origin_x,
        origin_y: params.origin_y,
    };

    match input.depth {
        Depth::B8 => process::<P8>(&ctx, &rows, input, output),
        Depth::B16 => process::<P16>(&ctx, &rows, input, output),
        Depth::B32 => process::<P32>(&ctx, &rows, input, output),
    }
    Ok(())
}

fn process<P: PixelT>(
    ctx: &FrameCtx,
    rows: &[SegmentRow],
    input: &InBuffer,
    output: &mut OutBuffer,
) {
    let px = output.depth.pixel_size();
    for y in 0..output.height {
        let row_off = y as usize * output.row_bytes;
        for x in 0..output.width {
            // buffer coords -> layer coords
            let world_x = x as f32 - ctx.origin_x;
            let world_y = y as f32 - ctx.origin_y;
            // RotatePoint(centerX, centerY, x, y, angleCos, -angleSin)
            let dx = world_x - ctx.center_x;
            let dy = world_y - ctx.center_y;
            let nsin = -ctx.angle_sin;
            let slice_x = dx * ctx.angle_cos - dy * nsin + ctx.center_x;
            // The legacy code rotates both coordinates but only ever reads
            // sliceX; sliceY is computed (and unused) exactly like RotatePoint.
            let slice_y = dx * nsin + dy * ctx.angle_cos + ctx.center_y;
            let _ = slice_y;

            let pixel = if rows.is_empty() {
                P::finalize(0.0, P::zero())
            } else {
                let idx = find_slice_index(rows, slice_x);
                if idx < 0 {
                    P::finalize(0.0, P::zero())
                } else {
                    let mut acc = Acc {
                        accum_a: 0.0,
                        best: P::zero(),
                        max_coverage: -1.0,
                    };
                    acc.accumulate(ctx, rows, idx, slice_x, world_x, world_y, input);
                    acc.accumulate(ctx, rows, idx - 1, slice_x, world_x, world_y, input);
                    acc.accumulate(ctx, rows, idx + 1, slice_x, world_x, world_y, input);
                    P::finalize(acc.accum_a, acc.best)
                }
            };

            // SAFETY: x < output.width and the row offset is derived from
            // the geometry-validated buffer, so the pixel slot is in bounds
            // and within this row; padding bytes are never touched.
            unsafe { pixel.store(output.data, row_off + x as usize * px) };
        }
    }
}
