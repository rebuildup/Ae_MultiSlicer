//! Failure injection at the core level: invalid parameters, depth mismatch,
//! buffer geometry errors. (The C-ABI-level injections — null pointers,
//! short buffers, huge values, misalignment, aliasing, panic containment —
//! live in render-ffi/tests/ffi_failure.rs.)

mod support;

use support::load_manifest;
use render_core::buffer::{BufferError, InBuffer, OutBuffer};
use render_core::{Depth, KernelError, Params};

fn base_params() -> Params {
    Params {
        shift_amount: 5.0,
        direction: 1,
        width: 1.0,
        num_slices: 5,
        anchor_x: 4.0,
        anchor_y: 4.0,
        angle_deg: 10.0,
        seed: 1,
        origin_x: 0.0,
        origin_y: 0.0,
    }
}

fn small_buffers(depth: Depth) -> (Vec<u8>, Vec<u8>) {
    // 4x4 pixels at the given depth: row_bytes = 4 * px, total = 16 * px
    let px = depth.pixel_size();
    (vec![0u8; 16 * px], vec![0u8; 16 * px])
}

#[test]
fn num_slices_out_of_legacy_range_is_rejected() {
    let manifest = load_manifest();
    let entry = &manifest.cases[0];
    let (input, mut out) = small_buffers(Depth::B8);
    let inb = InBuffer::new(&input, 4, 4, 4 * 4, Depth::B8).unwrap();
    let mut ob = OutBuffer::new(&mut out, 4, 4, 4 * 4, Depth::B8).unwrap();
    let _ = entry;

    for bad in [0, -1, 1001, i32::MAX] {
        let mut p = base_params();
        p.num_slices = bad;
        assert_eq!(
            render_core::render_frame(&p, &inb, &mut ob),
            Err(KernelError::InvalidParams(
                render_core::ParamsError::InvalidSliceCount
            )),
            "num_slices={bad} must be rejected"
        );
    }
    for good in [1, 2, 500, 1000] {
        let mut p = base_params();
        p.num_slices = good;
        assert!(
            render_core::render_frame(&p, &inb, &mut ob).is_ok(),
            "num_slices={good} must be accepted"
        );
    }
}

#[test]
fn depth_mismatch_is_rejected() {
    let input = vec![0u8; 16 * 4];
    let mut out = vec![0u8; 16 * 8];
    let inb = InBuffer::new(&input, 4, 4, 4 * 4, Depth::B8).unwrap();
    let mut ob = OutBuffer::new(&mut out, 4, 4, 4 * 8, Depth::B16).unwrap();
    assert_eq!(
        render_core::render_frame(&base_params(), &inb, &mut ob),
        Err(KernelError::DepthMismatch)
    );
}

#[test]
fn buffer_constructors_reject_bad_geometry() {
    let data = vec![0u8; 256];
    // length must be exactly row_bytes * height
    assert_eq!(
        InBuffer::new(&data[..255], 4, 4, 64, Depth::B8).unwrap_err(),
        BufferError::LengthMismatch
    );
    // row too small for width
    assert_eq!(
        InBuffer::new(&data, 4, 4, 15, Depth::B8).unwrap_err(),
        BufferError::RowTooSmall
    );
    // zero geometry
    assert_eq!(
        InBuffer::new(&data, 4, 0, 64, Depth::B8).unwrap_err(),
        BufferError::EmptyGeometry
    );
    // depth-16 row_bytes must still fit width channels
    assert_eq!(
        InBuffer::new(&data, 4, 4, 31, Depth::B16).unwrap_err(),
        BufferError::RowTooSmall
    );
    // height so large the allocation length can never match
    assert_eq!(
        InBuffer::new(&data, 4, u32::MAX, 16, Depth::B8).unwrap_err(),
        BufferError::LengthMismatch
    );
}
