//! Buffer-property tests: stride padding, origin invariance, unaligned
//! input tolerance, geometry validation.

mod support;

use render_core::buffer::{BufferError, InBuffer, OutBuffer};
use render_core::{Depth, Params};
use support::load_manifest;

fn sample_params(origin_x: f32, origin_y: f32) -> Params {
    Params {
        shift_amount: 12.0,
        direction: 1,
        width: 1.0,
        num_slices: 10,
        anchor_x: 16.0,
        anchor_y: 10.0,
        angle_deg: 15.0,
        seed: 7,
        origin_x,
        origin_y,
    }
}

/// Output row padding (stride > width * pixel_size) is never written.
#[test]
fn output_stride_padding_is_preserved() {
    let manifest = load_manifest();
    let entry = manifest
        .cases
        .iter()
        .find(|c| c.case == "d8_min_slices")
        .unwrap();
    let input = std::fs::read(support::golden_dir().join(&entry.input)).unwrap();
    let depth = Depth::B8;
    let out_stride = entry.in_width as usize * 4 + 9; // generous padding
    let mut out = vec![0xCDu8; out_stride * entry.in_height as usize];
    let inb = InBuffer::new(
        &input,
        entry.in_width,
        entry.in_height,
        entry.in_stride,
        depth,
    )
    .unwrap();
    let mut ob =
        OutBuffer::new(&mut out, entry.in_width, entry.in_height, out_stride, depth).unwrap();
    render_core::render_frame(&entry.ffi_params.to_core(), &inb, &mut ob).unwrap();

    support::assert_padding_untouched(&out, depth, entry.in_width, out_stride, 0xCD);
}

/// Origin invariance: the kernel is a pure function of layer coordinates, so
/// shifting the output window and the origin together produces the same
/// layer-space pixels (contract §4: FrameSetup origin semantics).
#[test]
fn origin_translation_invariance() {
    let manifest = load_manifest();
    let entry = manifest
        .cases
        .iter()
        .find(|c| c.case == "d8_rot90")
        .unwrap();
    let input = std::fs::read(support::golden_dir().join(&entry.input)).unwrap();
    let depth = Depth::B8;
    let (w, h, px) = (entry.in_width, entry.in_height, 4usize);

    // reference render: origin 0, exact-size output
    let p0 = sample_params(0.0, 0.0);
    let inb = InBuffer::new(&input, w, h, entry.in_stride, depth).unwrap();
    let mut out0 = vec![0u8; w as usize * px * h as usize];
    let mut ob0 = OutBuffer::new(&mut out0, w, h, w as usize * px, depth).unwrap();
    render_core::render_frame(&p0, &inb, &mut ob0).unwrap();

    // shifted render: output larger by margin on the top/left, origin = margin
    let margin = 13u32;
    let p1 = sample_params(margin as f32, margin as f32);
    let out_w = w + margin * 2;
    let out_h = h + margin * 2;
    let mut out1 = vec![0u8; out_w as usize * px * out_h as usize];
    let mut ob1 = OutBuffer::new(&mut out1, out_w, out_h, out_w as usize * px, depth).unwrap();
    render_core::render_frame(&p1, &inb, &mut ob1).unwrap();

    for y in 0..h as usize {
        for x in 0..w as usize {
            let a = &out0[y * w as usize * px + x * px..][..4];
            let b = &out1
                [(y + margin as usize) * out_w as usize * px + (x + margin as usize) * px..][..4];
            assert_eq!(a, b, "pixel ({x},{y}) differs after origin shift");
        }
    }
}

/// The core reads pixels unaligned (no alignment requirement on the safe
/// API level); an input buffer shifted by one byte must render identically.
#[test]
fn unaligned_input_buffer_renders_identically() {
    let manifest = load_manifest();
    let entry = manifest
        .cases
        .iter()
        .find(|c| c.case == "d8_many_slices")
        .unwrap();
    let file = std::fs::read(support::golden_dir().join(&entry.input)).unwrap();
    let depth = Depth::B8;
    let (w, h) = (entry.in_width, entry.in_height);

    // aligned view
    let mut out_aligned = vec![0u8; w as usize * 4 * h as usize];
    {
        let inb = InBuffer::new(&file, w, h, entry.in_stride, depth).unwrap();
        let mut ob = OutBuffer::new(&mut out_aligned, w, h, w as usize * 4, depth).unwrap();
        render_core::render_frame(&entry.ffi_params.to_core(), &inb, &mut ob).unwrap();
    }

    // unaligned view: same bytes, slice starting one byte later (padding at
    // the front of row 0 is never read because rows advance by stride)
    let mut shifted = vec![0xFFu8];
    shifted.extend_from_slice(&file);
    let shifted_view = &shifted[1..];
    let mut out_unaligned = vec![0u8; w as usize * 4 * h as usize];
    {
        let inb = InBuffer::new(shifted_view, w, h, entry.in_stride, depth).unwrap();
        let mut ob = OutBuffer::new(&mut out_unaligned, w, h, w as usize * 4, depth).unwrap();
        render_core::render_frame(&entry.ffi_params.to_core(), &inb, &mut ob).unwrap();
    }
    assert_eq!(out_aligned, out_unaligned);
}

/// Geometry validation of the buffer constructors.
#[test]
fn buffer_geometry_validation() {
    let data = vec![0u8; 64];
    assert_eq!(
        InBuffer::new(&data, 0, 4, 16, Depth::B8).unwrap_err(),
        BufferError::EmptyGeometry
    );
    assert_eq!(
        InBuffer::new(&data, 4, 4, 15, Depth::B8).unwrap_err(),
        BufferError::RowTooSmall
    );
    assert!(InBuffer::new(&data, 4, 4, 16, Depth::B8).is_ok());
    // row stride does not match the slice length: 17 * 4 != 64
    assert_eq!(
        InBuffer::new(&data, 4, 4, 17, Depth::B8).unwrap_err(),
        BufferError::LengthMismatch
    );
    // width so large that width * pixel_size overflows usize
    assert_eq!(
        InBuffer::new(&data, u32::MAX, 1, 1, Depth::B8).unwrap_err(),
        BufferError::RowTooSmall
    );
}

/// Depth handling of the safe API.
#[test]
fn depth_codes() {
    assert_eq!(Depth::from_code(8), Some(Depth::B8));
    assert_eq!(Depth::from_code(16), Some(Depth::B16));
    assert_eq!(Depth::from_code(32), Some(Depth::B32));
    assert_eq!(Depth::from_code(7), None);
    assert_eq!(Depth::from_code(0), None);
    assert_eq!(Depth::B16.pixel_size(), 8);
    assert_eq!(Depth::B32.pixel_size(), 16);
}
