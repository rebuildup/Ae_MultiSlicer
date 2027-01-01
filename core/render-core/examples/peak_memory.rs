//! Peak-memory measurement for the old-vs-new kernel comparison
//! (Issue #6 acceptance #3: "旧版と候補の…ピークメモリ").
//!
//! Renders the heavy cases (the ADR-0005 main loads) through each
//! implementation and reports the process memory metrics around the render:
//! buffer footprints are identical by construction, so the delta shows the
//! kernel's own transient allocation behavior.
//!
//! Usage (from core/, with the bench-ref feature for the ref side):
//!   cargo run -p render-core --release --features bench-ref \
//!     --example peak_memory > ../.tmp/peak-memory.json
//!
//! Output: one JSON object per line.

use render_core::buffer::{InBuffer, OutBuffer};
use render_core::{Depth, Params};

#[cfg(feature = "bench-ref")]
use bench_ref_abi::{multislicer_ref_render_frame, AcBufferBench, AcGeometryBench, AcParamsBench};

#[cfg(feature = "bench-ref")]
mod bench_ref_abi {
    // Mirrors of the shared ABI (must match core/render-ffi/include/
    // multislicer_render.h and ref/shim.cpp).
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct AcGeometryBench {
        pub width: u32,
        pub height: u32,
        pub row_bytes: usize,
    }

    #[repr(C)]
    pub struct AcBufferBench {
        pub ptr: *mut u8,
        pub geom: AcGeometryBench,
        pub depth: u8,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct AcParamsBench {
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

    extern "C" {
        // SAFETY: the ref kernel is built from the verbatim legacy extract
        // (ref/shim.cpp) via the cc crate when bench-ref is enabled; the
        // signature matches the shared C header.
        pub fn multislicer_ref_render_frame(
            params: *const AcParamsBench,
            input: *const AcBufferBench,
            output: *mut AcBufferBench,
        ) -> i32;
    }
}

struct Metrics {
    vm_hwm_bytes: u64,
    vm_rss_bytes: u64,
}

fn read_metrics() -> Metrics {
    let status = std::fs::read_to_string("/proc/self/status").expect("/proc/self/status");
    let mut hwm = 0u64;
    let mut rss = 0u64;
    for line in status.lines() {
        if let Some(v) = line.strip_prefix("VmHWM:") {
            hwm = v.trim().trim_end_matches(" kB").parse::<u64>().unwrap() * 1024;
        } else if let Some(v) = line.strip_prefix("VmRSS:") {
            rss = v.trim().trim_end_matches(" kB").parse::<u64>().unwrap() * 1024;
        }
    }
    Metrics {
        vm_hwm_bytes: hwm,
        vm_rss_bytes: rss,
    }
}

fn expansion(shift_amount: f32) -> u32 {
    if shift_amount < 0.001 {
        return 0;
    }
    (((shift_amount * 2.5).ceil() as i32) + 5).min(25000) as u32
}

struct Case {
    name: &'static str,
    width: u32,
    height: u32,
    depth: Depth,
}

fn params_for(w: u32, h: u32, exp: u32) -> Params {
    Params {
        shift_amount: 50.0,
        direction: 1,
        width: 1.0,
        num_slices: 500,
        anchor_x: (w / 2) as f32 - 0.5,
        anchor_y: (h / 2) as f32 - 0.5,
        angle_deg: 30.0,
        seed: 42,
        origin_x: exp as f32,
        origin_y: exp as f32,
    }
}

#[cfg(feature = "bench-ref")]
fn to_ffi(p: &Params) -> AcParamsBench {
    AcParamsBench {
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

fn report_json(
    case: &Case,
    imp: &str,
    input_bytes: usize,
    output_bytes: usize,
    before: &Metrics,
    after: &Metrics,
) -> String {
    format!(
        "{{\"case\": \"{}\", \"impl\": \"{}\", \"input_bytes\": {}, \"output_bytes\": {}, \
         \"rss_before_render_bytes\": {}, \"rss_after_render_bytes\": {}, \
         \"vm_hwm_bytes\": {}}}",
        case.name,
        imp,
        input_bytes,
        output_bytes,
        before.vm_rss_bytes,
        after.vm_rss_bytes,
        after.vm_hwm_bytes
    )
}

fn main() {
    // ADR-0005 main loads (heavy): 500 slices + 30deg rotation + shift 50.
    let cases = [
        Case {
            name: "1080p_heavy_d8",
            width: 1920,
            height: 1080,
            depth: Depth::B8,
        },
        Case {
            name: "4k_heavy_d8",
            width: 3840,
            height: 2160,
            depth: Depth::B8,
        },
        Case {
            name: "4k_heavy_d16",
            width: 3840,
            height: 2160,
            depth: Depth::B16,
        },
    ];

    for case in &cases {
        let exp = expansion(50.0);
        let out_w = case.width + exp * 2;
        let out_h = case.height + exp * 2;
        let px = case.depth.pixel_size();
        let in_stride = case.width as usize * px;
        let out_stride = out_w as usize * px;

        // Identical buffers for both implementations.
        let input = vec![0x40u8; in_stride * case.height as usize];
        let mut output = vec![0x5Au8; out_stride * out_h as usize];

        // --- rust ---
        {
            let params = params_for(case.width, case.height, exp);
            let before = read_metrics();
            {
                let inb =
                    InBuffer::new(&input, case.width, case.height, in_stride, case.depth).unwrap();
                let mut ob =
                    OutBuffer::new(&mut output, out_w, out_h, out_stride, case.depth).unwrap();
                render_core::render_frame(&params, &inb, &mut ob).expect("rust render");
            }
            let after = read_metrics();
            println!(
                "{}",
                report_json(case, "rust", input.len(), output.len(), &before, &after)
            );
        }

        // --- ref (legacy kernel via C ABI) ---
        #[cfg(feature = "bench-ref")]
        {
            let ffi_params = to_ffi(&params_for(case.width, case.height, exp));
            let before = read_metrics();
            {
                let inb = AcBufferBench {
                    ptr: input.as_ptr() as *mut u8,
                    geom: AcGeometryBench {
                        width: case.width,
                        height: case.height,
                        row_bytes: in_stride,
                    },
                    depth: case.depth.code(),
                };
                let mut ob = AcBufferBench {
                    ptr: output.as_mut_ptr(),
                    geom: AcGeometryBench {
                        width: out_w,
                        height: out_h,
                        row_bytes: out_stride,
                    },
                    depth: case.depth.code(),
                };
                // SAFETY: buffers outlive the call and do not alias.
                let st = unsafe { multislicer_ref_render_frame(&ffi_params, &inb, &mut ob) };
                assert_eq!(st, 0, "ref render failed");
            }
            let after = read_metrics();
            println!(
                "{}",
                report_json(case, "ref", input.len(), output.len(), &before, &after)
            );
        }
    }
}
