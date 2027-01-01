// Collects criterion benchmark results into verify/bench/results-<date>.json.
//
// Usage (after `cargo bench -p render-core --features bench-root` from core/):
//   bun scripts/collect-bench.mjs            # reads core/target/criterion
//
// Emits: median/p95 (µs), sample count, environment, commands, and the
// old-vs-new improvement summary required by SUPERVISION §5.4 / ADR-0005.

import { readdirSync, readFileSync, writeFileSync, mkdirSync, existsSync } from "node:fs";
import { execSync } from "node:child_process";

const CRIT_DIR = "core/target/criterion";
const OUT_DIR = "verify/bench";

if (!existsSync(CRIT_DIR)) {
  console.error(`no criterion results at ${CRIT_DIR}; run the benches first`);
  process.exit(1);
}

function walkEstimates(dir) {
  const results = [];
  const groups = readdirSync(CRIT_DIR, { withFileTypes: true })
    .filter((d) => d.isDirectory())
    .map((d) => d.name);
  for (const group of groups) {
    const gdir = `${CRIT_DIR}/${group}`;
    let benches;
    try {
      benches = readdirSync(gdir, { withFileTypes: true }).filter((d) => d.isDirectory());
    } catch {
      continue;
    }
    for (const bench of benches) {
      const newDir = `${gdir}/${bench.name}/new`;
      if (!existsSync(`${newDir}/estimates.json`)) continue;
      const est = JSON.parse(readFileSync(`${newDir}/estimates.json`, "utf8"));
      const sampleSize = (() => {
        try {
          return JSON.parse(readFileSync(`${newDir}/sample.json`, "utf8")).sampling_mode ?? null;
        } catch {
          return null;
        }
      })();
      results.push({
        group,
        bench: bench.name,
        median_us: est.median ? est.median.point_estimate / 1000 : null,
        median_ci_us: est.median
          ? [est.median.confidence_interval.lower_bound / 1000, est.median.confidence_interval.upper_bound / 1000]
          : null,
        p95_us: est["95%"] ? est["95%"].point_estimate / 1000 : null,
        raw_median_estimate_ns: est.median ? est.median.point_estimate : null,
        sampling_mode: sampleSize,
      });
    }
  }
  return results;
}

const results = walkEstimates();

// improvement summary: rust vs ref pairs within the same group+case
const pairs = [];
for (const r of results) {
  if (r.group !== "frame") continue;
  const other = r.bench.startsWith("rust/") ? "ref/" + r.bench.slice(5) : null;
  const ref = results.find((x) => x.group === "frame" && x.bench === other);
  const rust = results.find((x) => x.group === "frame" && x.bench === "rust/" + r.bench.slice(5));
  if (r.bench.startsWith("rust/") && ref && rust && ref.median_us && rust.median_us) {
    pairs.push({
      case: r.bench.slice(5),
      ref_median_us: ref.median_us,
      rust_median_us: rust.median_us,
      improvement_pct: (1 - rust.median_us / ref.median_us) * 100,
      ref_ci_us: ref.median_ci_us,
      rust_ci_us: rust.median_ci_us,
    });
  }
}

const env = {
  uname: execSync("uname -srm").toString().trim(),
  cpu: readFileSync("/proc/cpuinfo", "utf8").split("\n").find((l) => l.startsWith("model name")) ?? "unknown",
  rustc: execSync("rustc --version").toString().trim(),
  gpp: (() => { try { return execSync("g++ --version | head -1").toString().trim(); } catch { return "unknown"; } })(),
};

const report = {
  collected_at: new Date().toISOString(),
  environment: env,
  command: "cd core && cargo bench -p render-core --features bench-ref",
  ref_build: "cc crate, -O2 -fwrapv -ffp-contract=off (ref/shim.cpp, verbatim legacy kernel)",
  criterion_defaults: "warmup 3s, measurement 5s, sample_size 30 (frame) / 100 (table)",
  frame_benchmarks: results.filter((r) => r.group === "frame"),
  table_build_benchmarks: results.filter((r) => r.group === "table_build"),
  rust_vs_ref: pairs,
};

mkdirSync(OUT_DIR, { recursive: true });
const date = new Date().toISOString().slice(0, 10);
const out = `${OUT_DIR}/results-${date}.json`;
writeFileSync(out, JSON.stringify(report, null, 2) + "\n");
console.log(`wrote ${out} (${results.length} benches, ${pairs.length} rust/ref pairs)`);
for (const p of pairs) {
  console.log(
    `  ${p.case}: ref=${p.ref_median_us.toFixed(1)}us rust=${p.rust_median_us.toFixed(1)}us improvement=${p.improvement_pct.toFixed(1)}%`
  );
}
