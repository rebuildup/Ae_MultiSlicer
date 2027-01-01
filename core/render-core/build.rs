// Builds the legacy reference kernel (ref/shim.cpp) for the old-vs-new
// criterion benches when the `bench-ref` feature is enabled:
//   cargo bench -p render-core --features bench-ref
// The ref build mirrors the ref/Makefile flags (-O2, -fwrapv,
// -ffp-contract=off) so the comparison is release-vs-release.
use std::env;

fn main() {
    let feature = env::var_os("CARGO_FEATURE_BENCH_REF");
    if feature.is_none() {
        return;
    }
    let manifest = env::var("CARGO_MANIFEST_DIR").unwrap();
    let root = std::path::Path::new(&manifest)
        .ancestors()
        .nth(2)
        .unwrap()
        .to_path_buf();
    let ref_dir = root.join("ref");
    let inc_dir = root.join("core/render-ffi/include");

    println!(
        "cargo:rerun-if-changed={}",
        ref_dir.join("shim.cpp").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        ref_dir.join("multislicer_kernel.inc").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        ref_dir.join("ae_stub/kernel_defs.inc").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        ref_dir.join("ae_stub/ae_types.h").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        inc_dir.join("multislicer_render.h").display()
    );

    cc::Build::new()
        .cpp(true)
        .opt_level(2)
        .std("c++17")
        .flag("-fwrapv")
        .flag("-ffp-contract=off")
        .include(&ref_dir)
        .include(&inc_dir)
        .file(ref_dir.join("shim.cpp"))
        .compile("multislicer_ref");
}
