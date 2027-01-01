//! C ABI of the MultiSlicer render core (SUPERVISION.md §5.2, common FFI
//! skeleton idioms). The header twin is
//! core/render-ffi/include/multislicer_render.h.
//!
//! Contract highlights (docs/spec/render-core-contract.md §5):
//! * every call validates ptr / geometry / row_bytes / depth / alignment /
//!   aliasing with overflow-checked size math,
//! * panics are caught (`catch_unwind`) and reported as `AcStatus_Panic` —
//!   the boundary never unwinds and never aborts,
//! * no global mutable state; concurrent calls are safe (tested),
//! * `err`, when non-null, always receives the returned status.

use std::panic::{catch_unwind, AssertUnwindSafe};

use render_core::buffer::{InBuffer, OutBuffer};
use render_core::{Depth, Params};

/// Depth codes (must match the host layer mapping).
pub const AC_DEPTH_8: u8 = 8;
pub const AC_DEPTH_16: u8 = 16;
pub const AC_DEPTH_32: u8 = 32;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct AcGeometry {
    pub width: u32,
    pub height: u32,
    /// Bytes per row. Must be >= width * pixel_size. Padding is preserved.
    pub row_bytes: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct AcBuffer {
    pub ptr: *mut u8,
    pub geom: AcGeometry,
    /// 8: AE PF_Pixel8 x4 (premultiplied), 16: PF_Pixel16 x4 (0..32768),
    /// 32: PF_PixelFloat x4. Field order alpha, red, green, blue.
    pub depth: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcStatus {
    Ok = 0,
    NullArgument = 1,
    InvalidGeometry = 2,
    BufferTooSmall = 3,
    UnsupportedDepth = 4,
    Misaligned = 5,
    Aliased = 6,
    Overflow = 7,
    Panic = 8,
    Internal = 9,
}

/// Product-specific parameters (contract §6.1): the host passes the values
/// the legacy kernel consumed, after doing the fixed-point / downsample /
/// clamping conversions itself.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct AcParams {
    pub shift_amount: f32,
    pub direction: i32,
    pub width: f32,
    pub num_slices: i32,
    pub anchor_x: f32,
    pub anchor_y: f32,
    pub angle_deg: f32,
    pub seed: i32,
    pub origin_x: f32,
    pub origin_y: f32,
}

#[inline]
fn pixel_size(depth: u8) -> Result<usize, AcStatus> {
    match depth {
        AC_DEPTH_8 => Ok(4),
        AC_DEPTH_16 => Ok(8),
        AC_DEPTH_32 => Ok(16),
        _ => Err(AcStatus::UnsupportedDepth),
    }
}

struct BufferSliceInfo {
    ptr: *mut u8,
    width: u32,
    height: u32,
    row_bytes: usize,
    depth: u8,
}

/// Validate one buffer. Metadata only: the pointer is never dereferenced
/// here. SAFETY: the caller guarantees the pointer stays valid for the whole
/// call if validation succeeds.
fn validate_buffer(buf: &AcBuffer, who: &str) -> Result<BufferSliceInfo, AcStatus> {
    if buf.ptr.is_null() {
        return Err(AcStatus::NullArgument);
    }
    let px = pixel_size(buf.depth)?;
    if buf.geom.width == 0 || buf.geom.height == 0 {
        return Err(AcStatus::InvalidGeometry);
    }
    // Overflow-checked row size and total size.
    let min_row = (buf.geom.width as usize)
        .checked_mul(px)
        .ok_or(AcStatus::Overflow)?;
    if buf.geom.row_bytes < min_row {
        return Err(AcStatus::BufferTooSmall);
    }
    let total = (buf.geom.row_bytes as u64)
        .checked_mul(buf.geom.height as u64)
        .ok_or(AcStatus::Overflow)?;
    if total > usize::MAX as u64 {
        return Err(AcStatus::Overflow);
    }
    // Alignment: at least 2-byte for depth16, 4-byte for depth32.
    // (Common skeleton idiom; the lint is allowed to keep the skeleton
    // text identical across products — SUPERVISION.md §5.2/§5.3.)
    let need_align = match buf.depth {
        AC_DEPTH_8 => 1,
        AC_DEPTH_16 => 2,
        _ => 4,
    };
    #[allow(clippy::manual_is_multiple_of)]
    if (buf.ptr as usize) % need_align != 0 {
        return Err(AcStatus::Misaligned);
    }
    let _ = who;
    Ok(BufferSliceInfo {
        ptr: buf.ptr,
        width: buf.geom.width,
        height: buf.geom.height,
        row_bytes: buf.geom.row_bytes,
        depth: buf.depth,
    })
}

fn check_no_alias(inb: &BufferSliceInfo, outb: &BufferSliceInfo) -> Result<(), AcStatus> {
    let in_start = inb.ptr as usize;
    let in_len = (inb.row_bytes as u64)
        .checked_mul(inb.height as u64)
        .ok_or(AcStatus::Overflow)?;
    let in_end = in_start
        .checked_add(in_len as usize)
        .ok_or(AcStatus::Overflow)?;
    let out_start = outb.ptr as usize;
    let out_len = (outb.row_bytes as u64)
        .checked_mul(outb.height as u64)
        .ok_or(AcStatus::Overflow)?;
    let out_end = out_start
        .checked_add(out_len as usize)
        .ok_or(AcStatus::Overflow)?;
    if in_start < out_end && out_start < in_end {
        return Err(AcStatus::Aliased);
    }
    Ok(())
}

fn params_to_core(p: &AcParams) -> Params {
    Params {
        shift_amount: p.shift_amount,
        direction: p.direction,
        width: p.width,
        num_slices: p.num_slices,
        anchor_x: p.anchor_x,
        anchor_y: p.anchor_y,
        angle_deg: p.angle_deg,
        seed: p.seed,
        origin_x: p.origin_x,
        origin_y: p.origin_y,
    }
}

/// Kernel dispatch behind the validated buffers. `Panic` is reported for
/// any in-band failure the core cannot express; kernel parameter problems
/// are unreachable through the AE host (validated at ParamsSetup) and are
/// surfaced as `Internal` at this boundary.
///
/// # Safety
/// `in_info` / `out_info` must describe valid, non-aliasing buffers whose
/// pointers are valid and unmodified by other threads for the whole call.
fn dispatch(
    params: &AcParams,
    in_info: &BufferSliceInfo,
    out_info: &BufferSliceInfo,
) -> Result<(), AcStatus> {
    let depth = Depth::from_code(in_info.depth).ok_or(AcStatus::UnsupportedDepth)?;
    let core_params = params_to_core(params);

    // SAFETY: buffers were validated (lengths cover row_bytes * height);
    // the slices handed to the core are exactly the validated regions and
    // the two regions do not alias.
    unsafe {
        let in_slice =
            std::slice::from_raw_parts(in_info.ptr, in_info.row_bytes * in_info.height as usize);
        let input = InBuffer::new(
            in_slice,
            in_info.width,
            in_info.height,
            in_info.row_bytes,
            depth,
        )
        .map_err(|_| AcStatus::Internal)?;

        let out_len = out_info.row_bytes * out_info.height as usize;
        let out_slice = std::slice::from_raw_parts_mut(out_info.ptr, out_len);
        let mut output = OutBuffer::new(
            out_slice,
            out_info.width,
            out_info.height,
            out_info.row_bytes,
            depth,
        )
        .map_err(|_| AcStatus::Internal)?;

        render_core::render_frame(&core_params, &input, &mut output).map_err(|e| match e {
            render_core::KernelError::DepthMismatch => AcStatus::UnsupportedDepth,
            render_core::KernelError::InvalidParams(_) => AcStatus::Internal,
        })
    }
}

/// Entry point. `err`, when non-null, always receives the same status as the
/// return value.
///
/// # Safety
/// - `params` must be null or point to a valid `AcParams` for the whole call.
/// - `input`/`output` must be null or point to valid `AcBuffer` whose `ptr`
///   is valid for `row_bytes * height` bytes (aligned per depth) for the
///   whole call.
/// - Buffers must not be mutated concurrently from other threads.
/// - `output` and `input` must not alias.
#[no_mangle]
pub unsafe extern "C" fn multislicer_render_frame(
    params: *const AcParams,
    input: *const AcBuffer,
    output: *mut AcBuffer,
    err: *mut AcStatus,
) -> AcStatus {
    let set_err = |status| {
        if !err.is_null() {
            // SAFETY: `err` is null or a valid AcStatus slot (caller contract).
            unsafe { *err = status };
        }
        status
    };
    if params.is_null() || input.is_null() || output.is_null() {
        return set_err(AcStatus::NullArgument);
    }
    // SAFETY: pointers are non-null and valid per the caller contract.
    let params = unsafe { &*params };
    let in_buf = unsafe { &*input };
    let out_buf = unsafe { &*output };

    let in_info = match validate_buffer(in_buf, "input") {
        Ok(i) => i,
        Err(e) => return set_err(e),
    };
    let out_info = match validate_buffer(out_buf, "output") {
        Ok(i) => i,
        Err(e) => return set_err(e),
    };
    if in_buf.depth != out_buf.depth {
        return set_err(AcStatus::UnsupportedDepth);
    }
    if let Err(e) = check_no_alias(&in_info, &out_info) {
        return set_err(e);
    }

    // Panic containment: never unwind across the FFI boundary.
    let result = catch_unwind(AssertUnwindSafe(|| dispatch(params, &in_info, &out_info)));

    match result {
        Ok(Ok(())) => set_err(AcStatus::Ok),
        Ok(Err(e)) => set_err(e),
        Err(_) => set_err(AcStatus::Panic),
    }
}

/// Test-only hook used by tests/ffi_failure.rs to prove the panic-containment
/// idiom: forces a panic inside the `catch_unwind` scope and reports it as
/// `AcStatus_Panic` without unwinding.
///
/// # Safety
/// `err` must be null or a valid AcStatus slot.
#[cfg(test)]
#[no_mangle]
pub unsafe extern "C" fn multislicer_test_panic_contained(err: *mut AcStatus) -> AcStatus {
    let result = catch_unwind(AssertUnwindSafe(|| {
        panic!("intentional: panic containment test");
    }));
    let status = match result {
        Ok(()) => AcStatus::Ok,
        Err(_) => AcStatus::Panic,
    };
    if !err.is_null() {
        // SAFETY: valid slot per the caller contract.
        unsafe { *err = status };
    }
    status
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Panic containment: the catch_unwind idiom converts an in-band panic
    /// into `AcStatus_Panic` without unwinding past the boundary.
    #[test]
    fn panic_is_contained_and_reported() {
        let mut err = AcStatus::Ok;
        // SAFETY: err points to a valid AcStatus slot.
        let status = unsafe { multislicer_test_panic_contained(&mut err) };
        assert_eq!(status, AcStatus::Panic);
        assert_eq!(err, AcStatus::Panic);
    }
}
