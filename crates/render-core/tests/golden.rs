//! Golden equivalence (acceptance #1): the Rust core must reproduce the
//! legacy reference harness output **byte-for-byte** at every depth
//! (contract §7), with input/expected sha256 provenance, padding
//! preservation, RNG/trig bit-exactness fixtures, and a comparator
//! sensitivity self-check (negative control).

mod support;

use support::{assert_padding_untouched, compare_stats, load_manifest, render_case, sha256_hex};
use render_core::{rng::get_random_value, Depth, PF_RAD_PER_DEGREE};
use std::path::PathBuf;

#[derive(serde::Serialize, serde::Deserialize)]
struct ReportEntry {
    case: String,
    depth: u8,
    max_abs_err: f64,
    diff_pixels: usize,
    nonfinite: usize,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Report {
    compared_against: String,
    baseline_sha: String,
    tolerance: String,
    cases: Vec<ReportEntry>,
}

fn report_path() -> PathBuf {
    support::golden_dir().join("comparison-report.json")
}

fn build_report() -> Report {
    let manifest = load_manifest();
    let mut cases = Vec::new();
    for entry in &manifest.cases {
        let actual = render_case(entry);
        let expected = std::fs::read(support::golden_dir().join(&entry.expected)).unwrap();
        let depth = Depth::from_code(entry.depth).unwrap();
        let stats = compare_stats(depth, &actual, &expected, entry.out_width, entry.out_stride);
        cases.push(ReportEntry {
            case: entry.case.clone(),
            depth: entry.depth,
            max_abs_err: stats.max_abs_err,
            diff_pixels: stats.diff_pixels,
            nonfinite: stats.nonfinite,
        });
    }
    Report {
        compared_against: format!("ref harness golden ({})", manifest.generated_by),
        baseline_sha: manifest.baseline_sha.clone(),
        tolerance: "exact byte equality at depths 8/16/32 (contract §7; the ref-side \
                    iteration variance is 0, so the predefined tolerance is 0)"
            .to_string(),
        cases,
    }
}

#[test]
fn golden_byte_exact_all_cases() {
    let manifest = load_manifest();
    assert!(!manifest.cases.is_empty(), "golden manifest has no cases");
    for entry in &manifest.cases {
        let dir = support::golden_dir();
        let input = std::fs::read(dir.join(&entry.input)).expect("input.raw");
        let expected = std::fs::read(dir.join(&entry.expected)).expect("expected.raw");

        // provenance: sha256 recorded in the manifest matches the dumps
        assert_eq!(
            sha256_hex(&input),
            entry.sha256_input,
            "{}: input sha mismatch",
            entry.case
        );
        assert_eq!(
            sha256_hex(&expected),
            entry.sha256_expected,
            "{}: expected sha mismatch",
            entry.case
        );

        // the ref harness rendered each case twice into independent buffers
        // and compared: zero iteration variance is the acceptance basis.
        assert_eq!(entry.iteration_variance, 0, "{}", entry.case);

        let actual = render_case(entry);
        let depth = Depth::from_code(entry.depth).unwrap();

        // byte-for-byte equality (contract §7)
        assert_eq!(
            actual.len(),
            expected.len(),
            "{}: output length mismatch",
            entry.case
        );
        let stats = compare_stats(depth, &actual, &expected, entry.out_width, entry.out_stride);
        assert_eq!(
            stats,
            support::CompareStats::default(),
            "{}: not byte-exact (max_abs_err={}, diff_pixels={}, nonfinite={})",
            entry.case,
            stats.max_abs_err,
            stats.diff_pixels,
            stats.nonfinite
        );

        // stride padding preserved in the output; input padding untouched
        assert_padding_untouched(&actual, depth, entry.out_width, entry.out_stride, 0x5A);
        assert_padding_untouched(&input, depth, entry.in_width, entry.in_stride, 0xA5);
    }
}

#[test]
fn comparison_report_matches_committed() {
    let report = build_report();
    let path = report_path();
    if std::env::var("GOLDEN_WRITE_REPORT").is_ok() {
        let json = serde_json::to_string_pretty(&report).unwrap();
        std::fs::write(&path, json + "\n").unwrap();
        eprintln!("wrote {}", path.display());
        return;
    }
    let committed = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "cannot read {}: {e} (run with GOLDEN_WRITE_REPORT=1 to regenerate)",
            path.display()
        )
    });
    let committed: Report = serde_json::from_str(&committed).expect("comparison-report.json parse");
    assert_eq!(
        serde_json::to_value(&committed).unwrap(),
        serde_json::to_value(&report).unwrap(),
        "committed comparison-report.json is stale; regenerate with \
         GOLDEN_WRITE_REPORT=1 cargo test -p render-core --test golden"
    );
    // sanity: everything exact
    for c in &report.cases {
        assert_eq!(c.max_abs_err, 0.0);
        assert_eq!(c.diff_pixels, 0);
        assert_eq!(c.nonfinite, 0);
    }
}

/// M-1 negative example (contract §8.1): the legacy Render passed the output
/// WIDTH as the iterate row range, so on tall outputs (out_h > out_w) the
/// rows at and above the width were never rendered. The candidate renders
/// every row. The tall golden case pins both sides: `expected.raw` is the
/// full-range render (the candidate behavior, byte-exact) and
/// `legacy_range.raw` records what the legacy range semantics leave behind.
#[test]
fn tall_output_legacy_range_defect_is_pinned() {
    let manifest = load_manifest();
    let entry = manifest
        .cases
        .iter()
        .find(|c| c.case == "d8_tall_output")
        .expect("tall case present");
    assert!(
        entry.out_height > entry.out_width,
        "case must be tall (out_h > out_w), got {}x{}",
        entry.out_width,
        entry.out_height
    );

    let dir = support::golden_dir();
    let actual = render_case(entry);
    let expected = std::fs::read(dir.join(&entry.expected)).unwrap();
    let legacy_rel = entry.legacy_range.as_ref().expect("legacy_range recorded");
    let legacy = std::fs::read(dir.join(legacy_rel)).unwrap();

    // provenance
    assert_eq!(
        sha256_hex(&legacy),
        entry.sha256_legacy_range.as_deref().unwrap(),
        "legacy_range sha mismatch"
    );

    // the candidate output is the full-range render, byte-exact
    assert_eq!(&actual, &expected, "candidate must render every row");

    // the legacy-range render is bit-identical on the rows it covered...
    let legacy_rows = entry.out_width.min(entry.out_height) as usize;
    for y in 0..legacy_rows {
        let a = &legacy[y * entry.out_stride..(y + 1) * entry.out_stride];
        let b = &expected[y * entry.out_stride..(y + 1) * entry.out_stride];
        assert_eq!(a, b, "row {y} below the legacy range limit must match");
    }
    // ...and leaves every row at and above the width completely untouched
    // (still the 0x5A harness sentinel): the recorded defect.
    for y in legacy_rows..entry.out_height as usize {
        for b in &legacy[y * entry.out_stride..(y + 1) * entry.out_stride] {
            assert_eq!(*b, 0x5A, "legacy must leave row {y} untouched");
        }
    }
    // the defect is real: legacy and expected differ on the residual rows
    assert_ne!(
        &legacy[legacy_rows * entry.out_stride..],
        &expected[legacy_rows * entry.out_stride..]
    );
}

/// Negative control: the comparator must flag a single flipped pixel byte.
#[test]
fn comparator_detects_single_byte_mutation() {
    let manifest = load_manifest();
    let entry = &manifest.cases[0];
    let expected = std::fs::read(support::golden_dir().join(&entry.expected)).unwrap();
    let mut corrupted = expected.clone();
    corrupted[7] ^= 0x01; // one channel bit of pixel (1,0)
    let depth = Depth::from_code(entry.depth).unwrap();
    let stats = compare_stats(
        depth,
        &expected,
        &corrupted,
        entry.out_width,
        entry.out_stride,
    );
    assert!(stats.diff_pixels >= 1, "mutation went undetected");
    assert!(stats.max_abs_err > 0.0);
}

/// RNG bit-exactness fixture (ref/golden/rng/reference.bin): seeds 0..=100 ×
/// indices 0..=2048, produced by the verbatim legacy GetRandomValue.
#[test]
fn rng_fixture_bit_exact() {
    let data = std::fs::read(support::golden_dir().join("rng/reference.bin")).unwrap();
    let expect_len = (101 * 2049) * 4;
    assert_eq!(data.len(), expect_len, "reference.bin size");
    let mut off = 0usize;
    for seed in 0..=100i32 {
        for idx in 0..=2048i32 {
            let want = f32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]]);
            let got = get_random_value(seed, idx);
            assert_eq!(
                got.to_bits(),
                want.to_bits(),
                "GetRandomValue({seed}, {idx}): {got} != {want}"
            );
            off += 4;
        }
    }
}

/// Angle fixture (ref/golden/rng/angles_ref.bin): per whole degree -1080..1080
/// the triple (angleRad, cosf, sinf) with the double-literal PF_RAD_PER_DEGREE
/// path — the exact trigonometry of the legacy kernel.
#[test]
fn angle_fixture_bit_exact() {
    let data = std::fs::read(support::golden_dir().join("rng/angles_ref.bin")).unwrap();
    assert_eq!(data.len(), 2161 * 3 * 4, "angles_ref.bin size");
    let mut off = 0usize;
    for deg in -1080i32..=1080 {
        let rad = (deg as f32 as f64 * PF_RAD_PER_DEGREE) as f32;
        let cos = rad.cos();
        let sin = rad.sin();
        for v in [rad, cos, sin] {
            let want = f32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]]);
            assert_eq!(v.to_bits(), want.to_bits(), "angle {deg}deg component");
            off += 4;
        }
    }
}
