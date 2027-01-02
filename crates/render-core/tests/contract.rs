//! Contract tests (acceptance #4 / contract doc): the extracted legacy
//! contract (registration, match name, parameter order/types/ranges/
//! defaults/disk IDs, depths, kernel constants) is pinned in
//! tests/support/contract.json and cross-checked against the actual
//! repository sources and the live Rust constants, so a drift in either
//! direction fails CI.

mod support;

use render_core as core;
use serde_json::Value;
use std::path::Path;

fn fixture() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/contract.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn src(rel: &str) -> String {
    std::fs::read_to_string(support::repo_root().join(rel)).unwrap()
}

#[test]
fn pipl_registration_is_pinned() {
    let f = fixture();
    let pipl = &f["pipl"];
    let text = src("MultiSlicerPiPL.r");

    assert!(text.contains(&format!(
        "Name {{\n\t\t\t\"{}\"",
        pipl["name"].as_str().unwrap()
    )));
    assert!(text.contains(&format!(
        "Category {{\n\t\t\t\"{}\"",
        pipl["category"].as_str().unwrap()
    )));
    assert!(text.contains(&format!(
        "AE_Effect_Match_Name {{\n\t\t\t\"{}\"",
        pipl["match_name"].as_str().unwrap()
    )));
    assert!(text.contains(&format!(
        "AE_Effect_Version {{\n\t\t\t{}",
        pipl["ae_effect_version"].as_i64().unwrap()
    )));
    assert!(text.contains(&format!(
        "AE_Effect_Global_OutFlags {{\n\t\t\t{}",
        pipl["global_out_flags"].as_str().unwrap()
    )));
    assert!(text.contains(&format!(
        "AE_Effect_Global_OutFlags_2 {{\n\t\t\t{}",
        pipl["global_out_flags_2"].as_str().unwrap()
    )));
    assert!(text.contains("CodeWin64X86 {\"EffectMain\"}"));
    assert!(text.contains("CodeMacIntel64 {\"EffectMain\"}"));
    assert!(text.contains("CodeMacARM64 {\"EffectMain\"}"));
}

#[test]
fn effect_registration_call_is_pinned() {
    let f = fixture();
    let reg = &f["registration"];
    let text = src("MultiSlicer.cpp");
    assert!(text.contains(&format!("\"{}\"", reg["name_arg"].as_str().unwrap())));
    assert!(text.contains(&format!("\"{}\"", reg["match_name_arg"].as_str().unwrap())));
    assert!(text.contains(&format!("\"{}\"", reg["category_arg"].as_str().unwrap())));
    assert!(text.contains(&format!("\"{}\"", reg["entry_point_arg"].as_str().unwrap())));
}

#[test]
fn parameter_order_types_ranges_and_disk_ids_are_pinned() {
    let f = fixture();
    let header = src("MultiSlicer.h");
    let cpp = src("MultiSlicer.cpp");

    // enum ordering (index 0 = input layer, then 6 params)
    let expected_enums = [
        "MULTISLICER_INPUT = 0",
        "MULTISLICER_SHIFT",
        "MULTISLICER_WIDTH",
        "MULTISLICER_SLICES",
        "MULTISLICER_ANCHOR_POINT",
        "MULTISLICER_ANGLE",
        "MULTISLICER_SEED",
        "MULTISLICER_NUM_PARAMS",
    ];
    let mut last = 0;
    for e in expected_enums {
        let pos = header[last..]
            .find(e)
            .map(|p| p + last)
            .unwrap_or_else(|| panic!("enum {e} missing"));
        assert!(pos >= last, "enum {e} out of order");
        last = pos;
    }
    assert!(header.contains("SHIFT_DISK_ID = 1"));
    assert!(header.contains("MULTISLICER_NUM_PARAMS"));

    // ParamsSetup: macro order + disk ids
    let params = f["params"].as_array().unwrap();
    let mut search_from = cpp.find("ParamsSetup(").expect("ParamsSetup");
    for p in params {
        let kind = p["kind"].as_str().unwrap();
        // the disk id enum drops the MULTISLICER_ prefix (e.g. SHIFT_DISK_ID)
        let disk = format!(
            "{}_DISK_ID",
            p["enum"]
                .as_str()
                .unwrap()
                .trim_start_matches("MULTISLICER_")
        );
        // locate the next macro invocation after the previous one
        let next = cpp[search_from..]
            .find(kind)
            .unwrap_or_else(|| panic!("{kind} not found in order"))
            + search_from;
        search_from = next + kind.len();
        // the disk id token appears in the same macro call
        let call_end = cpp[search_from..].find(';').unwrap() + search_from;
        let call = &cpp[search_from - kind.len()..call_end];
        assert!(
            call.contains(disk.as_str()),
            "{kind} call does not reference {disk}: {call}"
        );
    }
    assert!(cpp.contains("out_data->num_params = MULTISLICER_NUM_PARAMS;"));
    assert_eq!(f["num_params"].as_i64().unwrap(), 7);
}

#[test]
fn parameter_ranges_and_defaults_are_pinned() {
    let f = fixture();
    let cpp = src("MultiSlicer.cpp");
    // Shift: (-10000, 10000, -500, 500, 0)
    assert!(cpp.contains(
        "PF_ADD_FLOAT_SLIDERX(STR(StrID_Shift_Param_Name), -10000, 10000, -500, 500, 0,"
    ));
    // Width: (0, 100, 0, 100, 100)
    assert!(cpp.contains("PF_ADD_FLOAT_SLIDERX(STR(StrID_Width_Param_Name), 0, 100, 0, 100, 100,"));
    // Slices: (1, 1000, 1, 50, 10)
    assert!(cpp.contains("PF_ADD_SLIDER(STR(StrID_Slices_Param_Name), 1, 1000, 1, 50, 10,"));
    // Anchor Point: (\"Anchor Point\", 50, 50, FALSE)
    assert!(cpp.contains("PF_ADD_POINT(\"Anchor Point\", MULTISLICER_ANCHOR_X_DFLT,"));
    let header = src("MultiSlicer.h");
    assert!(header.contains("#define MULTISLICER_ANCHOR_X_DFLT 50"));
    assert!(header.contains("#define MULTISLICER_ANCHOR_Y_DFLT 50"));
    // Angle default 0
    assert!(cpp.contains("PF_ADD_ANGLE(STR(StrID_Angle_Param_Name), MULTISLICER_ANGLE_DFLT,"));
    assert!(header_or_cpp_angle_default());
    // Seed: (0, 10000, 0, 500, 0)
    assert!(cpp.contains("PF_ADD_SLIDER(STR(StrID_Seed_Param_Name), 0, 10000, 0, 500, 0,"));

    // fixture must agree on the disk ids 1..6 in order
    let params = f["params"].as_array().unwrap();
    for (i, p) in params.iter().enumerate() {
        assert_eq!(p["disk_id"].as_i64().unwrap(), (i + 1) as i64);
        assert_eq!(p["index"].as_i64().unwrap(), (i + 1) as i64);
    }
}

fn header_or_cpp_angle_default() -> bool {
    src("MultiSlicer.h").contains("MULTISLICER_ANGLE_DFLT 0")
}

#[test]
fn depths_are_pinned() {
    let f = fixture();
    let depths = &f["depths"];
    assert_eq!(
        depths["host_supported"],
        serde_json::json!([8, 16]),
        "the plugin declares DEEP_COLOR_AWARE only"
    );
    assert_eq!(depths["ffi_supported"], serde_json::json!([8, 16, 32]));
    let cpp = src("MultiSlicer.cpp");
    assert!(cpp.contains("PF_OutFlag_DEEP_COLOR_AWARE"));
    assert!(!cpp.contains("PF_OutFlag2_FLOAT_COLOR_AWARE"));
}

#[test]
fn kernel_constants_match_legacy() {
    let f = fixture();
    let k = &f["kernel_constants"];
    assert_eq!(
        core::RANDOM_HASH_MULT1,
        k["random_hash_mult1"].as_i64().unwrap() as i32
    );
    assert_eq!(
        core::RANDOM_HASH_MULT2,
        k["random_hash_mult2"].as_i64().unwrap() as u32
    );
    assert_eq!(
        core::RANDOM_HASH_MASK,
        k["random_hash_mask"].as_i64().unwrap() as i32
    );
    assert_eq!(
        core::RANDOM_SINE_MULT,
        k["random_sine_mult"].as_f64().unwrap() as f32
    );
    assert_eq!(
        core::RANDOM_SINE_ADD,
        k["random_sine_add"].as_f64().unwrap() as f32
    );
    assert_eq!(
        core::DEFAULT_FEATHER,
        k["default_feather"].as_f64().unwrap() as f32
    );
    assert_eq!(
        core::BINARY_SEARCH_THRESHOLD,
        k["binary_search_threshold"].as_i64().unwrap() as i32
    );
    assert_eq!(
        core::COVERAGE_THRESHOLD,
        k["coverage_threshold"].as_f64().unwrap() as f32
    );
    assert_eq!(
        core::PF_RAD_PER_DEGREE,
        k["pf_rad_per_degree"].as_f64().unwrap()
    );
    assert_eq!(
        core::PF_MAX_CHAN16,
        k["pf_max_chan16"].as_f64().unwrap() as f32
    );

    // The kernel-only constants left MultiSlicer.h together with the kernel
    // (the host no longer uses them); their preserved verbatim copy is the
    // reference harness extract, pinned here instead.
    let defs = src("ref/ae_stub/kernel_defs.inc");
    for needle in [
        "#define RANDOM_HASH_MULT1 1099087",
        "#define RANDOM_HASH_MULT2 2654435761",
        "#define RANDOM_HASH_MASK 0x7FFFFFFF",
        "#define RANDOM_SINE_MULT 12.9898f",
        "#define RANDOM_SINE_ADD 43758.5453f",
        "#define DEFAULT_FEATHER 0.5f",
        "#define BINARY_SEARCH_THRESHOLD 8",
        "#define COVERAGE_THRESHOLD 0.001f",
        "#define SAMPLE_ROUND_OFFSET 0.5f",
        "#define FEATHER_SOFT_EDGE (2.0f * DEFAULT_FEATHER)",
        "#define FIXED_POINT_SCALE 65536.0f",
    ] {
        assert!(defs.contains(needle), "verbatim kernel defs lost: {needle}");
    }
    // The host keeps the constants it still uses (FrameSetup / early exit /
    // anchor conversion) — and only those.
    let header = src("MultiSlicer.h");
    for needle in [
        "#define FULL_WIDTH_THRESHOLD 1.0f",
        "#define WIDTH_TOLERANCE 0.0001f",
        "#define NO_EFFECT_THRESHOLD 0.001f",
        "#define FIXED_POINT_SCALE 65536.0f",
        "#define EXPANSION_MULTIPLIER 2.5f",
        "#define MAX_EXPANSION 25000",
    ] {
        assert!(header.contains(needle), "host constant lost: {needle}");
    }
    for gone in [
        "RANDOM_HASH_MULT1",
        "SliceSegment",
        "SliceContext",
        "BINARY_SEARCH_THRESHOLD",
    ] {
        assert!(
            !header.contains(gone),
            "kernel leftover in host header: {gone}"
        );
    }
    // PF_MAX_CHAN16 comes from the AE SDK, not MultiSlicer.h: pin the stub
    // the reference harness compiles the legacy kernel against.
    let stub = src("ref/ae_stub/sdk_types.h");
    assert!(stub.contains("#define PF_MAX_CHAN16 32768"));
}

#[test]
fn version_is_pinned() {
    let f = fixture();
    let v = &f["version"];
    let header = src("MultiSlicer.h");
    assert!(header.contains(&format!(
        "#define MAJOR_VERSION {}",
        v["major"].as_i64().unwrap()
    )));
    assert!(header.contains(&format!(
        "#define MINOR_VERSION {}",
        v["minor"].as_i64().unwrap()
    )));
    assert!(header.contains(&format!(
        "#define BUG_VERSION {}",
        v["bug"].as_i64().unwrap()
    )));
    assert!(header.contains(&format!(
        "#define BUILD_VERSION {}",
        v["build"].as_i64().unwrap()
    )));
    assert!(header.contains("#define STAGE_VERSION PF_Stage_DEVELOP"));
}
