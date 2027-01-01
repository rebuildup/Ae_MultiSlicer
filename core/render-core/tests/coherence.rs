//! Pins the lookup invariant the scanline-coherent slice-index cache in
//! `kernel::process` relies on (ADR-0005, Issue #8):
//!
//! `CalculateDivisionPoints` leaves `div_points[0..n]` strictly increasing
//! (insertion sort + minimum-spacing enforcement); only the final point
//! `div_points[n]` can fall below `div_points[n-1]`, producing an inverted
//! last segment whose strict interior `(div[n], div[n-1])` shadows the
//! interiors of earlier segments. The kernel cache accepts the cached
//! index only when both hold:
//!
//! 1. `slice_x` lies strictly inside the cached segment `(start, end)`,
//! 2. `slice_x <= last_end` where `last_end = div_points[n]` is the legacy
//!    early-out bound.
//!
//! Under those conditions the legacy-form `find_slice_index` provably
//! returns the cached segment's own index, so the cache is bit-identical
//! to the full lookup. These tests pin that property over well-formed and
//! degenerate tables, plus the shadow behavior that motivates condition 2.

use render_core::division::calculate_division_points;
use render_core::search::find_slice_index;
use render_core::segments::{initialize_slice_segments, precompute_segment_rows, SliceSegment};
use render_core::BINARY_SEARCH_THRESHOLD;

type Rows = Vec<render_core::segments::SegmentRow>;

/// Legacy `Render` context math for slice_length (contract §6.5), over the
/// layer geometry.
fn slice_length(w: u32, h: u32) -> f32 {
    2.0f32 * ((w as i64 * w as i64 + h as i64 * h as i64) as f32).sqrt()
}

/// Builds the per-frame tables exactly like `kernel::render_frame` and
/// returns `(div_points, rows)`.
fn build_tables(seed: i32, n: i32) -> (Vec<f32>, Rows) {
    let sl = slice_length(1920, 1080);
    let mut div_points = vec![0.0f32; n as usize + 1];
    calculate_division_points(seed, n, sl, &mut div_points);
    let mut segments = vec![SliceSegment::zeroed(); n as usize];
    initialize_slice_segments(seed, n, 1.0, 1.0, &div_points, &mut segments);
    let rows = precompute_segment_rows(&segments, 50.0);
    (div_points, rows)
}

/// Strictly-interior probes of a segment: one ULP inside each boundary
/// (exact float steps, sign-magnitude safe) plus interior samples.
fn interior_probes(seg: &render_core::segments::SegmentRow) -> Vec<f32> {
    if seg.slice_end <= seg.slice_start {
        return Vec::new();
    }
    vec![
        seg.slice_start.next_up(),
        seg.slice_end.next_down(),
        (seg.slice_start + seg.slice_end) * 0.5,
        (seg.slice_start * 3.0 + seg.slice_end) * 0.25,
        (seg.slice_start + seg.slice_end * 3.0) * 0.25,
    ]
}

#[test]
fn cache_predicate_hit_matches_full_lookup() {
    // sweep seeds/sizes over both well-formed and degenerate tables
    let mut checked = 0usize;
    let mut degenerate_tables = 0usize;
    for seed in [0i32, 1, 42, 777, 12345, 32767, -1, -9999] {
        for n in [BINARY_SEARCH_THRESHOLD + 1, 16, 64, 500, 1000] {
            let (div, rows) = build_tables(seed, n);
            let degenerate = div[(n - 1) as usize] > div[n as usize];
            if degenerate {
                degenerate_tables += 1;
            }
            let last_end = rows[rows.len() - 1].slice_end;
            for (i, seg) in rows.iter().enumerate() {
                for x in interior_probes(seg) {
                    // the exact cache-hit predicate of `kernel::process`
                    if x > seg.slice_start && x < seg.slice_end && x <= last_end {
                        assert_eq!(
                            find_slice_index(&rows, x),
                            i as i64,
                            "seed={seed} n={n} i={i} x={x} start={} end={} last_end={last_end}",
                            seg.slice_start,
                            seg.slice_end
                        );
                        checked += 1;
                    }
                }
            }
        }
    }
    assert!(checked > 1_000, "checked={checked}");
    // the sweep must cover both table shapes for the property to be pinned
    assert!(degenerate_tables > 0, "no degenerate table in sweep");
}

#[test]
fn degenerate_shadow_region_returns_last_segment() {
    // On a degenerate table (inverted last segment), a `slice_x` strictly
    // inside an earlier segment but above `last_end = div_points[n]` is
    // returned as `n-1` by the legacy lookup (early-out bound). This is the
    // ambiguity the `slice_x <= last_end` term of the cache predicate
    // excludes; it must stay deterministic.
    let mut found = 0usize;
    for seed in -4000i32..4000 {
        let n = 64;
        let (div, rows) = build_tables(seed, n);
        if div[(n - 1) as usize] <= div[n as usize] {
            continue; // well-formed table, no shadow region
        }
        let last_end = rows[rows.len() - 1].slice_end;
        for (i, seg) in rows[..rows.len() - 1].iter().enumerate() {
            for x in interior_probes(seg) {
                if x > seg.slice_start && x < seg.slice_end && x > last_end {
                    let a = find_slice_index(&rows, x);
                    let b = find_slice_index(&rows, x);
                    assert_eq!(a, b, "lookup not deterministic");
                    assert_eq!(
                        a,
                        (rows.len() - 1) as i64,
                        "seed={seed} i={i} x={x} last_end={last_end}: shadow rule changed"
                    );
                    found += 1;
                }
            }
        }
        if found > 0 {
            break; // one degenerate table with a non-empty shadow suffices
        }
    }
    assert!(found > 0, "no shadow probe found in seed sweep");
}
