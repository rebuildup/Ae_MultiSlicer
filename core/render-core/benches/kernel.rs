//! Old-vs-new kernel benchmarks (SUPERVISION.md §5.4, ADR-0005).
//!
//! Rust core (render_core::render_frame, in-process) vs the legacy kernel
//! compiled from the verbatim extract via the cc crate
//! (`multislicer_ref_render_frame`, C ABI, -O2 -fwrapv -ffp-contract=off —
//! the same flags as `make -C ref`). Both sides receive identical buffers
//! and parameters; each benchmark iteration renders one whole frame, so the
//! per-frame FFI overhead is included in the ref side exactly as a host
//! would pay it.
//!
//! Run: `cargo bench -p render-core --features bench-ref` (from core/).
//! `cargo test` / `cargo bench` without the feature compile the Rust-side
//! benches only (no C++ toolchain needed).

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};

use render_core::buffer::{InBuffer, OutBuffer};
use render_core::{Depth, Params};

// --- ref-side ABI mirrors (must match core/render-ffi/include/
// multislicer_render.h and ref/shim.cpp) ------------------------------

#[cfg(feature = "bench-ref")]
#[repr(C)]
#[derive(Clone, Copy)]
struct AcGeometryBench {
    width: u32,
    height: u32,
    row_bytes: usize,
}

#[cfg(feature = "bench-ref")]
#[repr(C)]
struct AcBufferBench {
    ptr: *mut u8,
    geom: AcGeometryBench,
    depth: u8,
}

#[cfg(feature = "bench-ref")]
extern "C" {
    fn multislicer_ref_render_frame(
        params: *const AcParamsBench,
        input: *const AcBufferBench,
        output: *mut AcBufferBench,
    ) -> i32;
}

// Real ABI param struct used by the extern above.
#[repr(C)]
#[derive(Clone, Copy)]
struct AcParamsBench {
    shift_amount: f32,
    direction: i32,
    width: f32,
    num_slices: i32,
    anchor_x: f32,
    anchor_y: f32,
    angle_deg: f32,
    seed: i32,
    origin_x: f32,
    origin_y: f32,
}

// --- input generation: same deterministic LCG as ref/harness.cpp --------

fn gen_input(w: u32, h: u32, depth: u8, case_index: u32) -> Vec<u8> {
    let px = match depth {
        8 => 4usize,
        16 => 8,
        _ => 16,
    };
    let stride = w as usize * px;
    let mut buf = vec![0xA5u8; stride * h as usize];
    let mut state = 1814246741u32.wrapping_add(case_index.wrapping_mul(2654435761));
    for y in 0..h {
        for x in 0..w {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            let v = state;
            let mut r = (v & 0xFF) as u8;
            let mut g = ((v >> 8) & 0xFF) as u8;
            let mut b = ((v >> 16) & 0xFF) as u8;
            let mut a = ((v >> 24) & 0xFF) as u8;
            if ((x ^ y) & 1) == 0 {
                std::mem::swap(&mut r, &mut b);
            }
            if y % 5 == 2 {
                a = 0;
            } else if y % 5 == 4 {
                a >>= 2;
            }
            if x % 16 < 8 {
                r ^= 0xC0;
                g ^= 0xC0;
                b ^= 0xC0;
            }
            let off = y as usize * stride + x as usize * px;
            match depth {
                8 => buf[off..off + 4].copy_from_slice(&[a, r, g, b]),
                16 => {
                    let c16 = |c: u8| ((c as u32 * 32768 + 127) / 255) as u16;
                    let chans = [c16(a), c16(r), c16(g), c16(b)];
                    for (i, ch) in chans.iter().enumerate() {
                        buf[off + i * 2..off + i * 2 + 2].copy_from_slice(&ch.to_le_bytes());
                    }
                }
                _ => {
                    let cf = |c: u8| (c as f32) * (1.0 / 255.0f32);
                    let chans = [cf(a), cf(r), cf(g), cf(b)];
                    for (i, ch) in chans.iter().enumerate() {
                        buf[off + i * 4..off + i * 4 + 4].copy_from_slice(&ch.to_le_bytes());
                    }
                }
            }
        }
    }
    buf
}

/// FrameSetup emulation (legacy expansion) to derive output geometry.
fn expansion(shift_amount: f32) -> u32 {
    if shift_amount < 0.001 {
        return 0;
    }
    let e = (shift_amount * 2.5).ceil() as i32 + 5;
    e.min(25000) as u32
}

struct FrameCase {
    name: &'static str,
    width: u32,
    height: u32,
    depth: u8,
    slices: i32,
    angle_deg: i32,
    shift: f32,
    width_param: f32,
    seed: i32,
}

const CASES: &[FrameCase] = &[
    // "light": minimum divisions, no rotation, small shift
    FrameCase {
        name: "1080p_light_d8",
        width: 1920,
        height: 1080,
        depth: 8,
        slices: 2,
        angle_deg: 0,
        shift: 5.0,
        width_param: 100.0,
        seed: 0,
    },
    // "heavy": main load — dense divisions + rotation + large shift
    FrameCase {
        name: "1080p_heavy_d8",
        width: 1920,
        height: 1080,
        depth: 8,
        slices: 500,
        angle_deg: 30,
        shift: 50.0,
        width_param: 100.0,
        seed: 42,
    },
    FrameCase {
        name: "4k_light_d8",
        width: 3840,
        height: 2160,
        depth: 8,
        slices: 2,
        angle_deg: 0,
        shift: 5.0,
        width_param: 100.0,
        seed: 0,
    },
    FrameCase {
        name: "4k_heavy_d8",
        width: 3840,
        height: 2160,
        depth: 8,
        slices: 500,
        angle_deg: 30,
        shift: 50.0,
        width_param: 100.0,
        seed: 42,
    },
    FrameCase {
        name: "4k_heavy_d16",
        width: 3840,
        height: 2160,
        depth: 16,
        slices: 500,
        angle_deg: 30,
        shift: 50.0,
        width_param: 100.0,
        seed: 42,
    },
];

fn params_for(case: &FrameCase, exp: u32) -> (Params, AcParamsBench) {
    let core = Params {
        shift_amount: case.shift.abs(),
        direction: if case.shift >= 0.0 { 1 } else { -1 },
        width: case.width_param / 100.0,
        num_slices: case.slices,
        anchor_x: (case.width / 2) as f32 - 0.5,
        anchor_y: (case.height / 2) as f32 - 0.5,
        angle_deg: case.angle_deg as f32,
        seed: case.seed,
        origin_x: exp as f32,
        origin_y: exp as f32,
    };
    let ffi = AcParamsBench {
        shift_amount: core.shift_amount,
        direction: core.direction,
        width: core.width,
        num_slices: core.num_slices,
        anchor_x: core.anchor_x,
        anchor_y: core.anchor_y,
        angle_deg: core.angle_deg,
        seed: core.seed,
        origin_x: core.origin_x,
        origin_y: core.origin_y,
    };
    (core, ffi)
}

fn bench_rust_and_ref(c: &mut Criterion) {
    let mut group = c.benchmark_group("frame");
    group.sample_size(30);

    for (ci, case) in CASES.iter().enumerate() {
        let exp = expansion(case.shift);
        let out_w = case.width + exp * 2;
        let out_h = case.height + exp * 2;
        let px = match case.depth {
            8 => 4usize,
            16 => 8,
            _ => 16,
        };
        let input = gen_input(case.width, case.height, case.depth, ci as u32);
        let out_len = out_w as usize * px * out_h as usize;
        #[allow(unused_variables)]
        let (core_params, ffi_params) = params_for(case, exp);
        let depth = Depth::from_code(case.depth).unwrap();

        group.throughput(Throughput::Bytes((out_len + input.len()) as u64));

        // Rust core
        group.bench_with_input(BenchmarkId::new("rust", case.name), &out_len, |b, &len| {
            b.iter_batched(
                || vec![0x5Au8; len],
                |mut out| {
                    let inb = InBuffer::new(
                        &input,
                        case.width,
                        case.height,
                        case.width as usize * px,
                        depth,
                    )
                    .unwrap();
                    let mut ob =
                        OutBuffer::new(&mut out, out_w, out_h, out_w as usize * px, depth).unwrap();
                    render_core::render_frame(&core_params, &inb, &mut ob).unwrap();
                    out
                },
                criterion::BatchSize::LargeInput,
            )
        });

        // Legacy kernel via C ABI
        #[cfg(feature = "bench-ref")]
        {
            let in_ptr = input.as_ptr() as *mut u8;
            group.bench_with_input(BenchmarkId::new("ref", case.name), &out_len, |b, &len| {
                b.iter_batched(
                    || vec![0x5Au8; len],
                    |mut out| unsafe {
                        let inb = AcBufferBench {
                            ptr: in_ptr,
                            geom: AcGeometryBench {
                                width: case.width,
                                height: case.height,
                                row_bytes: case.width as usize * px,
                            },
                            depth: case.depth,
                        };
                        let mut ob = AcBufferBench {
                            ptr: out.as_mut_ptr(),
                            geom: AcGeometryBench {
                                width: out_w,
                                height: out_h,
                                row_bytes: out_w as usize * px,
                            },
                            depth: case.depth,
                        };
                        let st = multislicer_ref_render_frame(&ffi_params, &inb, &mut ob);
                        assert_eq!(st, 0, "ref render failed");
                        out
                    },
                    criterion::BatchSize::LargeInput,
                )
            });
        }
    }
    group.finish();
}

/// Per-frame table build cost (division points + segments + precompute):
/// the "division table reuse" measurement required by Issue #6 — the table
/// is built once per frame and reused by every pixel.
fn bench_table(c: &mut Criterion) {
    let mut group = c.benchmark_group("table_build");
    group.sample_size(100);
    for &slices in &[2usize, 500] {
        group.bench_with_input(BenchmarkId::from_parameter(slices), &slices, |b, &n| {
            b.iter(|| {
                let slice_length = 2.0f32 * (4096f32 * 4096.0 + 2420.0 * 2420.0f32).sqrt();
                let mut div = vec![0.0f32; n + 1];
                render_core::division::calculate_division_points(
                    42,
                    n as i32,
                    slice_length,
                    &mut div,
                );
                let mut segs = vec![render_core::segments::SliceSegment::zeroed(); n];
                render_core::segments::initialize_slice_segments(
                    42, n as i32, 1.0, 1.0, &div, &mut segs,
                );
                render_core::segments::precompute_segment_rows(&segs, 50.0)
            })
        });
    }
    group.finish();
}

criterion_group!(benches, bench_rust_and_ref, bench_table);
criterion_main!(benches);
