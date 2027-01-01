//! Old-vs-candidate binary comparison driver (SUPERVISION §5.5, ADR-0003 §b).
//!
//! Loads the OLD and the CANDIDATE plugin binaries in SEPARATE PROCESSES
//! (one child run per plugin binary), renders the same fixed inputs through
//! the aexlo runtime, and compares the outputs. Failure classification:
//! UNIMPLEMENTED_SUITE / STUB_MISSING / TIMEOUT / PIXEL_MISMATCH / OK.
//!
//! Usage:
//!   aexlo_compare render  <plugin> <case-name> <output.raw>   # child mode
//!   aexlo_compare compare --old <old.aex> --new <new.aex> [--out report.json]
//!
//! Status: designed and reviewed against the aexlo 0.1 README API
//! (`Host::get().load`, `set_input_layer`, `set_param`, `render_frame`,
//! `read_output`). NOT_RUN in this environment (Linux): aexlo runs on
//! Windows x64 / macOS arm64 only. Executed by
//! .github/workflows/verify.yml (workflow_dispatch) once the SDK secret is
//! usable; adjust the aexlo pin / API drift noted in Cargo.toml at that
//! time.

mod cases;

use cases::{Case, Depth, CASES};
use std::process::{Command, Stdio};
use std::time::Duration;

#[derive(serde::Serialize)]
struct CaseResult {
    case: String,
    status: String,
    detail: String,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("render") => child_render(&args[2..]),
        Some("compare") => parent_compare(&args[2..]),
        _ => {
            eprintln!("usage: aexlo_compare render <plugin> <case> <out.raw> | compare --old <bin> --new <bin> [--out report.json]");
            std::process::exit(2);
        }
    }
}

/// Child mode: load ONE plugin binary and render one case. Runs in its own
/// process so a native crash in either binary cannot poison the comparison.
fn child_render(args: &[String]) {
    let (plugin, case_name, out_path) = match args {
        [p, c, o] => (p, c, o),
        _ => {
            eprintln!("render mode needs <plugin> <case> <out.raw>");
            std::process::exit(2);
        }
    };
    let case = CASES
        .iter()
        .find(|c| c.name == case_name)
        .unwrap_or_else(|| panic!("unknown case {case_name}"));

    let result = render_case(plugin, case);
    match result {
        Ok(bytes) => {
            std::fs::write(out_path, &bytes).expect("write output dump");
            // machine-readable status on stdout for the parent
            println!("{{\"status\":\"OK\"}}");
        }
        Err((class, detail)) => {
            println!(
                "{{\"status\":\"{class}\",\"detail\":{}}}",
                serde_json::to_string(&detail).unwrap()
            );
            std::process::exit(1);
        }
    }
}

/// Renders one case through aexlo. Errors are pre-classified.
fn render_case(plugin_path: &str, case: &Case) -> Result<Vec<u8>, (String, String)> {
    use aexlo::{Host, Layer, ParamValue, Time};

    let mut fx = Host::get()
        .load(plugin_path)
        .map_err(|e| ("LOAD_FAILURE".to_string(), format!("{e}")))?;

    // input layer from the deterministic generator
    let mut state = 1814246741u32;
    match case.depth {
        Depth::B8 => {
            let mut layer = Layer::<aexlo::Depth8>::black(case.width, case.height);
            for y in 0..case.height {
                for x in 0..case.width {
                    let [a, r, g, b] = case.input_pixel(x, y, &mut state);
                    layer.set_pixel(x, y, [r, g, b, a]);
                }
            }
            fx.set_input_layer(layer);
        }
        Depth::B16 => {
            let mut layer = Layer::<aexlo::Depth16>::black(case.width, case.height);
            for y in 0..case.height {
                for x in 0..case.width {
                    let [a, r, g, b] = case.input_pixel(x, y, &mut state);
                    let c16 = |c: u8| ((c as u32 * 32768 + 127) / 255) as u16;
                    layer.set_pixel(x, y, [c16(r), c16(g), c16(b), c16(a)]);
                }
            }
            fx.set_input_layer(layer);
        }
    }

    // parameter indices follow the contract (docs/spec/render-core-contract.md §2)
    fx.set_param(1, ParamValue::Float(case.shift))
        .map_err(|e| ("PARAM_FAILURE".to_string(), format!("{e}")))?;
    fx.set_param(2, ParamValue::Float(case.width_raw))
        .map_err(|e| ("PARAM_FAILURE".to_string(), format!("{e}")))?;
    fx.set_param(3, ParamValue::Int(case.slices))
        .map_err(|e| ("PARAM_FAILURE".to_string(), format!("{e}")))?;
    fx.set_param(4, ParamValue::Float2(case.anchor_x, case.anchor_y))
        .map_err(|e| ("PARAM_FAILURE".to_string(), format!("{e}")))?;
    fx.set_param(5, ParamValue::Float(case.angle_deg))
        .map_err(|e| ("PARAM_FAILURE".to_string(), format!("{e}")))?;
    fx.set_param(6, ParamValue::Int(case.seed))
        .map_err(|e| ("PARAM_FAILURE".to_string(), format!("{e}")))?;

    fx.set_time(Time::frame(0, 30));
    fx.render_frame()
        .map_err(|e| ("UNIMPLEMENTED_SUITE".to_string(), format!("{e}")))?;

    match case.depth {
        Depth::B8 => {
            let output = fx
                .read_output()
                .map_err(|e| ("STUB_MISSING".to_string(), format!("{e}")))?;
            Ok(output.as_raw().to_vec())
        }
        Depth::B16 => {
            let output = fx
                .read_output()
                .map_err(|e| ("STUB_MISSING".to_string(), format!("{e}")))?;
            Ok(output.as_raw().to_vec())
        }
    }
}

/// Parent mode: spawn one child process per (plugin, case), watchdog each,
/// then byte-compare the dumps.
fn parent_compare(args: &[String]) {
    let mut old = String::new();
    let mut new = String::new();
    let mut out = String::from("aexlo-compare-report.json");
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--old" => {
                old = args[i + 1].clone();
                i += 2;
            }
            "--new" => {
                new = args[i + 1].clone();
                i += 2;
            }
            "--out" => {
                out = args[i + 1].clone();
                i += 2;
            }
            _ => {
                eprintln!("unknown flag {}", args[i]);
                std::process::exit(2);
            }
        }
    }
    assert!(!old.is_empty() && !new.is_empty(), "--old/--new required");

    let timeout = Duration::from_secs(120);
    let tmp = std::path::Path::new(".tmp-aexlo");
    std::fs::create_dir_all(tmp).unwrap();

    let mut results = Vec::new();
    let mut failed = 0;
    for case in CASES {
        let old_dump = tmp.join(format!("{}.old.raw", case.name));
        let new_dump = tmp.join(format!("{}.new.raw", case.name));

        let st_old = run_child(&old, case, &old_dump, timeout);
        let st_new = run_child(&new, case, &new_dump, timeout);

        let status = match (&st_old, &st_new) {
            (Ok(()), Ok(())) => {
                let a = std::fs::read(&old_dump).unwrap();
                let b = std::fs::read(&new_dump).unwrap();
                if a == b {
                    "OK".to_string()
                } else {
                    "PIXEL_MISMATCH".to_string()
                }
            }
            (Err(e), _) => e.clone(),
            (_, Err(e)) => e.clone(),
        };
        let detail = format!(
            "old={:?} new={:?}",
            st_old.clone().err().unwrap_or_default(),
            st_new.clone().err().unwrap_or_default()
        );
        if status != "OK" {
            failed += 1;
        }
        results.push(CaseResult {
            case: case.name.to_string(),
            status: status.clone(),
            detail,
        });
    }

    let report = serde_json::json!({
        "old_binary": old,
        "new_binary": new,
        "cases": results,
        "failed": failed,
    });
    std::fs::write(&out, serde_json::to_string_pretty(&report).unwrap()).unwrap();
    println!("report written to {out} (failed cases: {failed})");
    std::process::exit(if failed == 0 { 0 } else { 1 });
}

/// Runs one child render with a process-level watchdog; the TIMEOUT
/// classification comes from here.
fn run_child(
    plugin: &str,
    case: &Case,
    dump: &std::path::Path,
    timeout: Duration,
) -> Result<(), String> {
    use std::io::Read;

    let exe = std::env::current_exe().unwrap();
    let mut child = Command::new(exe)
        .arg("render")
        .arg(plugin)
        .arg(case.name)
        .arg(dump)
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("spawn child");

    let deadline = std::time::Instant::now() + timeout;
    let status = loop {
        match child.try_wait().unwrap() {
            Some(status) => break status,
            None => {
                if std::time::Instant::now() > deadline {
                    let _ = child.kill();
                    return Err("TIMEOUT".to_string());
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    };

    // the child prints {"status":"CLASS",...} on stdout
    let mut stdout = String::new();
    if let Some(mut s) = child.stdout.take() {
        let _ = s.read_to_string(&mut stdout);
    }
    if status.success() {
        return Ok(());
    }
    let class = serde_json::from_str::<serde_json::Value>(&stdout)
        .ok()
        .and_then(|v| v["status"].as_str().map(String::from))
        .unwrap_or_else(|| "CHILD_FAILURE".to_string());
    Err(class)
}
