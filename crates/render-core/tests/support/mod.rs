//! Shared helpers for the render-core integration tests.
#![allow(dead_code)] // different tests use different parts

use render_core::{Depth, InBuffer, OutBuffer, Params};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub fn repo_root() -> PathBuf {
    // crates/render-core -> repo root
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../")
        .canonicalize()
        .unwrap()
}

pub fn golden_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("MULTISLICER_GOLDEN_DIR") {
        return PathBuf::from(dir);
    }
    repo_root().join("verify/golden")
}

pub fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>()
}

#[derive(serde::Deserialize)]
pub struct Manifest {
    pub generated_by: String,
    pub baseline_sha: String,
    pub cases: Vec<CaseEntry>,
}

#[derive(serde::Deserialize, Clone)]
pub struct CaseEntry {
    pub case: String,
    pub depth: u8,
    pub in_width: u32,
    pub in_height: u32,
    pub in_stride: usize,
    pub out_width: u32,
    pub out_height: u32,
    pub out_stride: usize,
    #[allow(dead_code)]
    pub iteration_variance: i32,
    pub ffi_params: FfiParams,
    pub input: String,
    pub expected: String,
    pub sha256_input: String,
    pub sha256_expected: String,
    /// Present only for the tall-output case (contract §8.1 / M-1): the
    /// legacy iterate row-range render, recorded as the negative example.
    #[serde(default)]
    pub legacy_range: Option<String>,
    #[serde(default)]
    pub sha256_legacy_range: Option<String>,
}

#[derive(serde::Deserialize, Clone)]
pub struct FfiParams {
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

impl FfiParams {
    pub fn to_core(&self) -> Params {
        Params {
            shift_amount: self.shift_amount,
            direction: self.direction,
            width: self.width,
            num_slices: self.num_slices,
            anchor_x: self.anchor_x,
            anchor_y: self.anchor_y,
            angle_deg: self.angle_deg,
            seed: self.seed,
            origin_x: self.origin_x,
            origin_y: self.origin_y,
        }
    }
}

pub fn load_manifest() -> Manifest {
    let path = golden_dir().join("manifest.json");
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    serde_json::from_str(&raw).expect("manifest.json parse")
}

pub fn render_case(entry: &CaseEntry) -> Vec<u8> {
    let dir = golden_dir();
    let input = std::fs::read(dir.join(&entry.input)).expect("input.raw");
    let depth = Depth::from_code(entry.depth).unwrap();
    let params = entry.ffi_params.to_core();
    let mut out = vec![0x5Au8; entry.out_stride * entry.out_height as usize];
    let inb = InBuffer::new(
        &input,
        entry.in_width,
        entry.in_height,
        entry.in_stride,
        depth,
    )
    .unwrap();
    let mut ob = OutBuffer::new(
        &mut out,
        entry.out_width,
        entry.out_height,
        entry.out_stride,
        depth,
    )
    .unwrap();
    render_core::render_frame(&params, &inb, &mut ob).expect("render");
    out
}

/// Per-pixel comparison statistics for the equivalence report.
#[derive(Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CompareStats {
    pub diff_pixels: usize,
    pub max_abs_err: f64,
    pub nonfinite: usize,
}

/// Compares actual vs expected at the pixel level (padding is ignored:
/// padding preservation is asserted separately).
pub fn compare_stats(
    depth: Depth,
    actual: &[u8],
    expected: &[u8],
    width: u32,
    stride: usize,
) -> CompareStats {
    let px = depth.pixel_size();
    let height = actual.len() / stride;
    let mut stats = CompareStats::default();
    for y in 0..height {
        for x in 0..width as usize {
            let off = y * stride + x * px;
            let a = &actual[off..off + px];
            let e = &expected[off..off + px];
            let mut differs = false;
            match depth {
                Depth::B8 => {
                    for i in 0..4 {
                        let d = (a[i] as i32 - e[i] as i32).abs() as f64;
                        if d > 0.0 {
                            differs = true;
                        }
                        stats.max_abs_err = stats.max_abs_err.max(d);
                    }
                }
                Depth::B16 => {
                    for i in 0..4 {
                        let av = u16::from_le_bytes([a[i * 2], a[i * 2 + 1]]);
                        let ev = u16::from_le_bytes([e[i * 2], e[i * 2 + 1]]);
                        let d = (av as i32 - ev as i32).abs() as f64;
                        if d > 0.0 {
                            differs = true;
                        }
                        stats.max_abs_err = stats.max_abs_err.max(d);
                    }
                }
                Depth::B32 => {
                    for i in 0..4 {
                        let av = f32::from_le_bytes([
                            a[i * 4],
                            a[i * 4 + 1],
                            a[i * 4 + 2],
                            a[i * 4 + 3],
                        ]);
                        if !av.is_finite() {
                            stats.nonfinite += 1;
                        }
                        let ev = f32::from_le_bytes([
                            e[i * 4],
                            e[i * 4 + 1],
                            e[i * 4 + 2],
                            e[i * 4 + 3],
                        ]);
                        let d = (av - ev).abs() as f64;
                        if d > 0.0 {
                            differs = true;
                        }
                        stats.max_abs_err = stats.max_abs_err.max(d);
                    }
                }
            }
            if differs {
                stats.diff_pixels += 1;
            }
        }
    }
    stats
}

/// Asserts the row padding bytes are untouched (still the sentinel).
pub fn assert_padding_untouched(buf: &[u8], depth: Depth, width: u32, stride: usize, sentinel: u8) {
    let px = depth.pixel_size();
    let height = buf.len() / stride;
    for y in 0..height {
        for i in (width as usize * px)..stride {
            assert_eq!(
                buf[y * stride + i],
                sentinel,
                "padding byte at row {y} offset {i} was modified"
            );
        }
    }
}
