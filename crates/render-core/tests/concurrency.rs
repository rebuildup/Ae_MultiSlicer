//! Concurrency: the render core holds no mutable global state; the same
//! inputs render identically from many threads simultaneously (SUPERVISION
//! §5.2, "same seed reproduces under parallel rendering" — Issue #6).

mod support;

use support::{load_manifest, render_case, CaseEntry};
use render_core::buffer::{InBuffer, OutBuffer};
use render_core::{Depth, Params};
use std::sync::Arc;

fn render_into(entry: &CaseEntry, input: &[u8], params: &Params, out: &mut [u8]) {
    let depth = Depth::from_code(entry.depth).unwrap();
    let inb = InBuffer::new(
        input,
        entry.in_width,
        entry.in_height,
        entry.in_stride,
        depth,
    )
    .expect("input buffer");
    let mut ob = OutBuffer::new(
        out,
        entry.out_width,
        entry.out_height,
        entry.out_stride,
        depth,
    )
    .expect("output buffer");
    render_core::render_frame(params, &inb, &mut ob).expect("render");
}

/// The same case rendered concurrently by many threads is byte-identical to
/// the single-threaded golden output.
#[test]
fn concurrent_same_input_renders_identically() {
    let manifest = load_manifest();
    let entry = manifest
        .cases
        .iter()
        .find(|c| c.case == "d8_many_slices")
        .expect("case");
    let input = Arc::new(std::fs::read(support::golden_dir().join(&entry.input)).unwrap());
    let expected = render_case(entry);
    let params = Arc::new(entry.ffi_params.to_core());
    let entry = Arc::new(entry.clone());

    let threads = 16;
    let results: Vec<Vec<u8>> = std::thread::scope(|s| {
        let mut handles = Vec::new();
        for _ in 0..threads {
            let input = Arc::clone(&input);
            let params = Arc::clone(&params);
            let entry = Arc::clone(&entry);
            handles.push(s.spawn(move || {
                let mut out = vec![0x5Au8; entry.out_stride * entry.out_height as usize];
                render_into(&entry, &input, &params, &mut out);
                out
            }));
        }
        handles
            .into_iter()
            .map(|h| h.join().expect("thread"))
            .collect()
    });

    for (i, out) in results.iter().enumerate() {
        assert_eq!(
            out, &expected,
            "thread {i}: concurrent render diverged from golden"
        );
    }
}

/// Different cases rendered concurrently (mixed seeds, depths and angles)
/// each match their single-threaded golden output.
#[test]
fn concurrent_mixed_cases_render_identically() {
    let manifest = load_manifest();
    let picks = [
        "d8_default",
        "d16_default",
        "d32_default",
        "d8_seed_alt",
        "d8_rot90",
        "d32_seeded",
    ];
    let mut jobs = Vec::new();
    for name in picks {
        let entry = manifest
            .cases
            .iter()
            .find(|c| c.case == name)
            .expect("case");
        let input = std::fs::read(support::golden_dir().join(&entry.input)).unwrap();
        let expected = render_case(entry);
        jobs.push((entry.clone(), input, expected));
    }
    let jobs = Arc::new(jobs);
    let iter = 4; // each thread renders every case, to interleave heavily

    std::thread::scope(|s| {
        let mut handles = Vec::new();
        for _ in 0..8 {
            let jobs = Arc::clone(&jobs);
            handles.push(s.spawn(move || {
                for _ in 0..iter {
                    for (entry, input, expected) in jobs.iter() {
                        let mut out = vec![0x5Au8; entry.out_stride * entry.out_height as usize];
                        render_into(entry, input, &entry.ffi_params.to_core(), &mut out);
                        assert_eq!(&out, expected, "case {}", entry.case);
                    }
                }
            }));
        }
        for h in handles {
            h.join().expect("thread");
        }
    });
}
