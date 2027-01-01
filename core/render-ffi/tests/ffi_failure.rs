//! C-ABI failure injection (SUPERVISION §5.2 / contract §5): null pointers,
//! invalid geometry, short buffers, unsupported depth, misalignment,
//! aliasing, overflow-sized geometry, status reporting through `err`, and
//! panic containment (no unwinding across the boundary). Also one happy
//! path proving the FFI entry produces the same bytes as the pure core.

use render_core::buffer::{InBuffer, OutBuffer};
use render_core::{Depth, Params};
use render_ffi::*;

fn core_params() -> Params {
    Params {
        shift_amount: 12.0,
        direction: 1,
        width: 1.0,
        num_slices: 10,
        anchor_x: 32.0,
        anchor_y: 20.0,
        angle_deg: 15.0,
        seed: 7,
        origin_x: 0.0,
        origin_y: 0.0,
    }
}

fn ac_params() -> AcParams {
    let p = core_params();
    AcParams {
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

fn buffer(ptr: *mut u8, w: u32, h: u32, row_bytes: usize, depth: u8) -> AcBuffer {
    AcBuffer {
        ptr,
        geom: AcGeometry {
            width: w,
            height: h,
            row_bytes,
        },
        depth,
    }
}

/// SAFETY in these tests: every pointer handed to the FFI is either null
/// (invalid on purpose) or backed by a live allocation kept alive for the
/// whole call.
#[test]
fn null_arguments_report_null_argument() {
    let mut in_buf = vec![0u8; 16 * 4];
    let mut out_buf = vec![0u8; 16 * 4];
    let params = ac_params();
    let mut err = AcStatus::Ok;

    let ib = buffer(in_buf.as_mut_ptr(), 4, 4, 16, 8);
    let mut ob = buffer(out_buf.as_mut_ptr(), 4, 4, 16, 8);

    unsafe {
        assert_eq!(
            multislicer_render_frame(std::ptr::null(), &ib, &mut ob, &mut err),
            AcStatus::NullArgument
        );
        assert_eq!(err, AcStatus::NullArgument);
        assert_eq!(
            multislicer_render_frame(&params, std::ptr::null(), &mut ob, &mut err),
            AcStatus::NullArgument
        );
        // null err pointer is allowed: status comes back on the return value
        assert_eq!(
            multislicer_render_frame(&params, &ib, std::ptr::null_mut(), std::ptr::null_mut()),
            AcStatus::NullArgument
        );
    }
}

#[test]
fn null_buffer_pointer_reports_null_argument() {
    let mut in_buf = vec![0u8; 16 * 4];
    let params = ac_params();
    let ib = buffer(in_buf.as_mut_ptr(), 4, 4, 16, 8);
    let mut ob = buffer(std::ptr::null_mut(), 4, 4, 16, 8);
    unsafe {
        assert_eq!(
            multislicer_render_frame(&params, &ib, &mut ob, std::ptr::null_mut()),
            AcStatus::NullArgument
        );
    }
}

#[test]
fn invalid_geometry_is_reported() {
    let mut in_buf = vec![0u8; 16 * 4];
    let mut out_buf = vec![0u8; 16 * 4];
    let params = ac_params();
    let mut err = AcStatus::Ok;
    unsafe {
        let mut ob = buffer(out_buf.as_mut_ptr(), 4, 4, 16, 8);
        let zero_w = buffer(in_buf.as_mut_ptr(), 0, 4, 16, 8);
        assert_eq!(
            multislicer_render_frame(&params, &zero_w, &mut ob, &mut err),
            AcStatus::InvalidGeometry
        );
        assert_eq!(err, AcStatus::InvalidGeometry);
        let zero_h = buffer(in_buf.as_mut_ptr(), 4, 0, 16, 8);
        assert_eq!(
            multislicer_render_frame(&params, &zero_h, &mut ob, std::ptr::null_mut()),
            AcStatus::InvalidGeometry
        );
    }
}

#[test]
fn short_row_bytes_report_buffer_too_small() {
    let mut in_buf = vec![0u8; 15 * 4];
    let mut out_buf = vec![0u8; 16 * 4];
    let params = ac_params();
    let ib = buffer(in_buf.as_mut_ptr(), 4, 4, 15, 8); // needs 16
    let mut ob = buffer(out_buf.as_mut_ptr(), 4, 4, 16, 8);
    unsafe {
        assert_eq!(
            multislicer_render_frame(&params, &ib, &mut ob, std::ptr::null_mut()),
            AcStatus::BufferTooSmall
        );
        // depth 16 needs 32 bytes/row
        let mut in16 = vec![0u8; 31 * 4];
        let ib16 = buffer(in16.as_mut_ptr(), 4, 4, 31, 16);
        let mut ob16 = buffer(out_buf.as_mut_ptr(), 4, 4, 32, 16);
        assert_eq!(
            multislicer_render_frame(&params, &ib16, &mut ob16, std::ptr::null_mut()),
            AcStatus::BufferTooSmall
        );
    }
}

#[test]
fn unsupported_depth_is_reported() {
    let mut in_buf = vec![0u8; 16 * 4];
    let mut out_buf = vec![0u8; 16 * 4];
    let params = ac_params();
    unsafe {
        for bad in [0u8, 1, 7, 24, 64, 255] {
            let ib = buffer(in_buf.as_mut_ptr(), 4, 4, 16, bad);
            let mut ob = buffer(out_buf.as_mut_ptr(), 4, 4, 16, bad);
            assert_eq!(
                multislicer_render_frame(&params, &ib, &mut ob, std::ptr::null_mut()),
                AcStatus::UnsupportedDepth,
                "depth {bad}"
            );
        }
        // mixed depths also unsupported (both buffers individually valid)
        let mut out16 = vec![0u8; 32 * 4];
        let ib8 = buffer(in_buf.as_mut_ptr(), 4, 4, 16, 8);
        let mut ob16 = buffer(out16.as_mut_ptr(), 4, 4, 32, 16);
        assert_eq!(
            multislicer_render_frame(&params, &ib8, &mut ob16, std::ptr::null_mut()),
            AcStatus::UnsupportedDepth
        );
    }
}

#[test]
fn misaligned_pointers_are_reported() {
    let mut in_buf = vec![0u8; 17 * 4];
    let mut out_buf = vec![0u8; 17 * 4];
    let params = ac_params();
    unsafe {
        // depth 16: pointer must be 2-byte aligned
        let ib = buffer(in_buf.as_mut_ptr().add(1), 4, 4, 32, 16);
        let mut ob = buffer(out_buf.as_mut_ptr(), 4, 4, 32, 16);
        assert_eq!(
            multislicer_render_frame(&params, &ib, &mut ob, std::ptr::null_mut()),
            AcStatus::Misaligned
        );
        let ib_ok = buffer(in_buf.as_mut_ptr(), 4, 4, 32, 16);
        let mut ob_bad = buffer(out_buf.as_mut_ptr().add(1), 4, 4, 32, 16);
        assert_eq!(
            multislicer_render_frame(&params, &ib_ok, &mut ob_bad, std::ptr::null_mut()),
            AcStatus::Misaligned
        );
        // depth 32: 4-byte alignment
        let mut in32 = vec![0u8; 65 * 4];
        let mut out32 = vec![0u8; 65 * 4];
        let ib32 = buffer(in32.as_mut_ptr().add(2), 4, 4, 64, 32);
        let mut ob32 = buffer(out32.as_mut_ptr(), 4, 4, 64, 32);
        assert_eq!(
            multislicer_render_frame(&params, &ib32, &mut ob32, std::ptr::null_mut()),
            AcStatus::Misaligned
        );
    }
}

#[test]
fn aliased_buffers_are_reported() {
    let mut buf = vec![0u8; 16 * 4];
    let params = ac_params();
    unsafe {
        let ib = buffer(buf.as_mut_ptr(), 4, 4, 16, 8);
        let mut ob = buffer(buf.as_mut_ptr(), 4, 4, 16, 8);
        assert_eq!(
            multislicer_render_frame(&params, &ib, &mut ob, std::ptr::null_mut()),
            AcStatus::Aliased
        );
        // overlapping (not identical) regions are also aliasing
        let mut big = vec![0u8; 64];
        let ib = buffer(big.as_mut_ptr(), 4, 4, 16, 8);
        let mut ob = buffer(big.as_mut_ptr().add(8), 4, 4, 16, 8);
        assert_eq!(
            multislicer_render_frame(&params, &ib, &mut ob, std::ptr::null_mut()),
            AcStatus::Aliased
        );
    }
}

#[test]
fn huge_geometry_reports_overflow() {
    let mut in_buf = vec![0u8; 16 * 4];
    let mut out_buf = vec![0u8; 16 * 4];
    let params = ac_params();
    unsafe {
        // row_bytes * height overflows u64 (the only overflow reachable on
        // 64-bit targets: width * pixel_size maxes out at 16 * 2^32)
        let ib2 = buffer(in_buf.as_mut_ptr(), 4, 4, 16, 8);
        let mut ob2 = buffer(out_buf.as_mut_ptr(), 4, u32::MAX, usize::MAX, 8);
        assert_eq!(
            multislicer_render_frame(&params, &ib2, &mut ob2, std::ptr::null_mut()),
            AcStatus::Overflow
        );
    }
}

#[test]
fn happy_path_matches_pure_core() {
    let mut in_buf = vec![0u8; 4 * 4 * 4];
    for (i, b) in in_buf.iter_mut().enumerate() {
        *b = (i * 37 % 251) as u8;
    }
    let mut out_ffi = vec![0u8; 4 * 4 * 4];
    let mut out_core = vec![0u8; 4 * 4 * 4];
    let params = ac_params();
    unsafe {
        let ib = buffer(in_buf.as_mut_ptr(), 4, 4, 16, 8);
        let mut ob = buffer(out_ffi.as_mut_ptr(), 4, 4, 16, 8);
        let mut err = AcStatus::Internal;
        assert_eq!(
            multislicer_render_frame(&params, &ib, &mut ob, &mut err),
            AcStatus::Ok
        );
        assert_eq!(err, AcStatus::Ok);
    }
    // same input through the pure core
    {
        let inb = InBuffer::new(&in_buf, 4, 4, 16, Depth::B8).unwrap();
        let mut ob = OutBuffer::new(&mut out_core, 4, 4, 16, Depth::B8).unwrap();
        render_core::render_frame(&core_params(), &inb, &mut ob).unwrap();
    }
    assert_eq!(out_ffi, out_core);
}
