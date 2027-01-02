// Collects criterion benchmark results into verify/bench/results-<date>.json.
//
// Usage (after `cargo bench -p render-core --features bench-ref` from crates/):
//   bun scripts/collect-bench.mjs            # reads crates/target/criterion
//
// Emits: median/p95 (us), sample counts, environment, commands, and the
// old-vs-new improvement summary required by SUPERVISION §5.4 / ADR-0005.
// Criterion layout: <group>/<...path...>/new/estimates.json
// (e.g. frame/rust/1080p_light_d8/new/estimates.json).

import { readdirSync, readFileSync, writeFileSync, mkdirSync, existsSync } from "node:fs";
import { execSync } from "node:child_process";

const CRIT_DIR = "crates/target/criterion";
const OUT_DIR = "verify/bench";

if (!existsSync(CRIT_DIR)) {
  console.error(`no criterion results at ${CRIT_DIR}; run the benches first`);
  process.exit(1);
}

function walk(dir, group, rest, results) {
  if (existsSync(`${dir}/new/estimates.json`)) {
    const est = JSON.parse(readFileSync(`${dir}/new/estimates.json`, "utf8"));
    let samplingMode = null;
    try {
      const sample = JSON.parse(readFileSync(`${dir}/new/sample.json`, "utf8"));
      samplingMode = sample.sampling_mode ?? null;
    } catch {}
    // p95 from the raw samples (criterion's estimates.json has no p95):
    // per-iteration time = times[i] / iters[i]
    let p95Us = null;
    let samples = null;
    try {
      const sample = JSON.parse(readFileSync(`${dir}/new/sample.json`, "utf8"));
      samples = (sample.times ?? []).length;
      const perIter = (sample.times ?? []).map((t, i) => t / sample.iters[i]);
      perIter.sort((a, b) => a - b);
      if (perIter.length > 0) {
        const idx = Math.min(perIter.length - 1, Math.ceil(0.95 * perIter.length) - 1);
        p95Us = perIter[idx] / 1000;
      }
    } catch {}
    results.push({
      group,
      bench: rest.join("/"),
      median_us: est.median ? est.median.point_estimate / 1000 : null,
      median_ci_us: est.median
        ? [
            est.median.confidence_interval.lower_bound / 1000,
            est.median.confidence_interval.upper_bound / 1000,
          ]
        : null,
      p95_us: p95Us,
      samples,
      raw_median_estimate_ns: est.median ? est.median.point_estimate : null,
      sampling_mode: samplingMode,
    });
    return;
  }
  let entries;
  try {
    entries = readdirSync(dir, { withFileTypes: true });
  } catch {
    return;
  }
  for (const e of entries.filter((d) => d.isDirectory() && d.name !== "report")) {
    walk(`${dir}/${e.name}`, group, [...rest, e.name], results);
  }
}

const results = [];
for (const g of readdirSync(CRIT_DIR, { withFileTypes: true }).filter((d) => d.isDirectory())) {
  walk(`${CRIT_DIR}/${g.name}`, g.name, [], results);
}

// improvement summary: rust vs ref pairs within the frame group
const pairs = [];
for (const r of results) {
  if (r.group !== "frame" || !r.bench.startsWith("rust/")) continue;
  const caseName = r.bench.slice(5);
  const ref = results.find((x) => x.group === "frame" && x.bench === `ref/${caseName}`);
  if (ref && ref.median_us && r.median_us) {
    pairs.push({
      case: caseName,
      ref_median_us: ref.median_us,
      rust_median_us: r.median_us,
      improvement_pct: (1 - r.median_us / ref.median_us) * 100,
      ref_ci_us: ref.median_ci_us,
      rust_ci_us: r.median_ci_us,
      ref_p95_us: ref.p95_us,
      rust_p95_us: r.p95_us,
    });
  }
}

const env = {
  uname: execSync("uname -srm").toString().trim(),
  cpu: (readFileSync("/proc/cpuinfo", "utf8").split("\n").find((l) => l.startsWith("model name")) || "unknown").trim(),
  cores: execSync("nproc").toString().trim(),
  loadavg_at_collect: readFileSync("/proc/loadavg", "utf8").trim(),
  rustc: execSync("rustc --version").toString().trim(),
  gpp: (() => {
    try {
      return execSync("g++ --version | head -1").toString().trim();
    } catch {
      return "unknown";
    }
  })(),
};

// peak-memory measurements (render-core examples/peak_memory.rs)
let peakMemory = null;
if (existsSync(".tmp/peak-memory.json")) {
  peakMemory = readFileSync(".tmp/peak-memory.json", "utf8")
    .split("\n")
    .map((l) => l.trim())
    .filter((l) => l.length > 0)
    .map((l) => JSON.parse(l));
}

const report = {
  collected_at: new Date().toISOString(),
  environment: env,
  peak_memory: peakMemory,
  command: "cd crates && cargo bench -p render-core --features bench-ref",
  ref_build: "cc crate, -O2 -fwrapv -ffp-contract=off (ref/shim.cpp, verbatim legacy kernel)",
  criterion_defaults: "warmup 3s, measurement 5s, sample_size 30 (frame group)",
  frame_benchmarks: results.filter((r) => r.group === "frame"),
  table_build_benchmarks: results.filter((r) => r.group === "table_build"),
  rust_vs_ref: pairs,
};

mkdirSync(OUT_DIR, { recursive: true });
const date = new Date().toISOString().slice(0, 10);
const out = `${OUT_DIR}/results_${date.replaceAll("-", "_")}.json`;
writeFileSync(out, JSON.stringify(report, null, 2) + "\n");
console.log(`wrote ${out} (${results.length} benches, ${pairs.length} rust/ref pairs)`);
for (const p of pairs) {
  console.log(
    `  ${p.case}: ref=${p.ref_median_us.toFixed(1)}us rust=${p.rust_median_us.toFixed(1)}us improvement=${p.improvement_pct.toFixed(1)}%`
  );
}
