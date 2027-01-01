// Golden generator driver for the MultiSlicer reference harness.
//
// Builds the fixed inputs defined in docs/spec/render-core-contract.md and
// ref/README.md, renders them through the VERBATIM legacy kernel
// (multislicer_ref_render_frame in shim.cpp), and dumps:
//
//   verify/golden/cases/<case>/input.raw      raw input buffer (with padding)
//   verify/golden/cases/<case>/expected.raw  raw expected output (with padding)
//   verify/golden/manifest.json              per-case provenance + sha256
//   verify/golden/rng/rng_ref.bin            GetRandomValue table (bit-exact ref)
//   verify/golden/rng/angles_ref.bin         angle cos/sin table (bit-exact ref)
//
// Every case is rendered TWICE into independent buffers and compared with
// memcmp: the recorded iteration_variance is the evidence for the
// "deterministic reference / zero iteration variance" acceptance basis.
//
// Entry points: `make -C ref golden` (write to verify/golden) and
// `make -C ref check-golden` (regenerate into .tmp and byte-compare).

#include "ae_stub/ae_types.h"

#include "multislicer_render.h"
#include "sha256.h"

#include "ae_stub/kernel_defs.inc" // verbatim constants (FrameSetup thresholds)

#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

// Implemented in shim.cpp over the verbatim legacy GetRandomValue.
extern "C" float ref_GetRandomValue(int32_t seed, int32_t index);

// ref shim entries (legacy kernel behind the same ABI as the Rust core).
extern "C" AcStatus multislicer_ref_render_frame(const AcParams *params,
                                                const AcBuffer *input,
                                                AcBuffer *output);
// legacy iterate row-range semantics (contract §8.1 known defect M-1)
extern "C" AcStatus multislicer_ref_render_frame_rows(const AcParams *params,
                                                     const AcBuffer *input,
                                                     AcBuffer *output,
                                                     long row_limit);

#ifndef BASELINE_SHA
#define BASELINE_SHA "c5bf994b6de6f562564037aed00902ef50e51fd7"
#endif

static size_t pixel_size_public(uint8_t depth) {
  switch (depth) {
  case 8:
    return 4;
  case 16:
    return 8;
  case 32:
    return 16;
  default:
    return 0;
  }
}

// --- input generation -------------------------------------------------------
// Deterministic, documented in ref/README.md §Input generation. The golden
// inputs are committed, so nothing else needs to reproduce this algorithm.

static uint16_t chan16(uint8_t v) { return (uint16_t)((v * 32768u + 127u) / 255u); }

static void generate_input(uint8_t *buf, size_t row_bytes, uint32_t w,
                          uint32_t h, uint8_t depth, uint32_t case_index) {
  uint32_t state = 1814246741u + case_index * 2654435761u;
  const size_t px = pixel_size_public(depth);
  for (uint32_t y = 0; y < h; y++) {
    uint8_t *row = buf + (size_t)y * row_bytes;
    for (uint32_t x = 0; x < w; x++) {
      state = state * 1664525u + 1013904223u;
      const uint32_t v = state;
      uint8_t r = v & 0xFFu;
      uint8_t g = (v >> 8) & 0xFFu;
      uint8_t b = (v >> 16) & 0xFFu;
      uint8_t a = (v >> 24) & 0xFFu;
      if (((x ^ y) & 1u) == 0u) {
        uint8_t t = r;
        r = b;
        b = t;
      }
      if ((y % 5u) == 2u) {
        a = 0;
      } else if ((y % 5u) == 4u) {
        a = (uint8_t)(a >> 2);
      }
      if ((x % 16u) < 8u) {
        r ^= 0xC0;
        g ^= 0xC0;
        b ^= 0xC0;
      }
      uint8_t *dst = row + (size_t)x * px;
      if (depth == 8) {
        dst[0] = a;
        dst[1] = r;
        dst[2] = g;
        dst[3] = b;
      } else if (depth == 16) {
        uint16_t chans[4] = {chan16(a), chan16(r), chan16(g), chan16(b)};
        memcpy(dst, chans, sizeof(chans));
      } else {
        float chans[4] = {(float)a * (1.0f / 255.0f), (float)r * (1.0f / 255.0f),
                          (float)g * (1.0f / 255.0f),
                          (float)b * (1.0f / 255.0f)};
        memcpy(dst, chans, sizeof(chans));
      }
    }
    // row padding sentinel (input): must never be read by the kernel
    for (size_t i = (size_t)w * px; i < row_bytes; i++) {
      row[i] = 0xA5;
    }
  }
}

// --- case table --------------------------------------------------------------

struct Case {
  const char *name;
  uint8_t depth;
  uint32_t in_w, in_h;
  size_t in_pad;  // extra bytes per input row beyond width*px
  size_t out_pad; // extra bytes per output row beyond width*px
  float shift_raw;
  float width_raw; // 0..100
  int32_t slices;
  float anchor_x_raw, anchor_y_raw; // pixels (pre-clamp)
  int angle_deg;
  int32_t seed;
  float resolution_scale;
  // true: also dump `legacy_range.raw` — the LEGACY iterate row-range
  // semantics (rows >= output width left untouched; contract §8.1 / M-1)
  bool legacy_range_dump;
};

// Coverage of the Issue #6 conditions: fixed/different seed, minimum/many
// divisions, rotation (incl. negative angle + 90deg), negative shift,
// downscaled rendering, boundary before/exact/after (dense 500-slice case +
// hard-edge inputs), non-zero origin (FrameSetup expansion), transparency,
// all depths, padded strides, anchor clamping.
static const Case kCases[] = {
    {"d8_default", 8, 33, 21, 3, 5, 12.0f, 100.0f, 10, 50.0f, 50.0f, 0, 0, 1.0f, false},
    {"d16_default", 16, 33, 21, 2, 2, 12.0f, 100.0f, 10, 50.0f, 50.0f, 0, 0, 1.0f, false},
    {"d32_default", 32, 33, 21, 8, 4, 12.0f, 100.0f, 10, 50.0f, 50.0f, 0, 0, 1.0f, false},
    {"d8_seed_alt", 8, 33, 21, 1, 7, -15.0f, 100.0f, 25, 16.0f, 10.0f, 5, 1234, 1.0f, false},
    {"d8_min_slices", 8, 33, 21, 0, 0, 9.0f, 100.0f, 2, 16.0f, 10.0f, 15, 77, 1.0f, false},
    {"d8_many_slices", 8, 33, 21, 3, 1, 20.0f, 100.0f, 500, 16.5f, 10.5f, -30, 42, 1.0f, false},
    {"d8_rot90", 8, 33, 21, 3, 3, 8.0f, 100.0f, 16, 16.0f, 10.0f, 90, 5, 1.0f, false},
    {"d8_no_shift_partial_width", 8, 33, 21, 5, 5, 0.0f, 40.0f, 7, 16.0f, 10.0f, 0, 3, 1.0f, false},
    {"d16_small_shift", 16, 33, 21, 2, 6, 0.5f, 100.0f, 100, 16.0f, 10.0f, 45, 11, 1.0f, false},
    {"d8_transparent", 8, 33, 21, 2, 2, 25.0f, 80.0f, 8, 16.0f, 10.0f, 10, 88, 1.0f, false},
    {"d32_seeded", 32, 33, 21, 4, 4, -17.0f, 60.0f, 64, 16.0f, 10.0f, 33, 999, 1.0f, false},
    {"d8_downscale", 8, 33, 21, 3, 3, 30.0f, 100.0f, 12, 16.0f, 10.0f, 20, 50, 0.5f, false},
    // M-1: portrait input + expansion -> tall output (out_h > out_w).
    // expected.raw = full-range render (candidate behavior); the extra
    // legacy_range.raw records the legacy iterate width-as-row-range defect.
    {"d8_tall_output", 8, 21, 33, 3, 3, 12.0f, 100.0f, 10, 10.0f, 16.0f, 0, 3, 1.0f, true},
    // m-4: 16bpp negative shift + rotation coverage
    {"d16_neg_shift_rot", 16, 33, 21, 2, 4, -18.0f, 100.0f, 40, 16.0f, 10.0f, 37, 55, 1.0f, false},
    {"d16_rot_seed", 16, 33, 21, 4, 2, -7.0f, 90.0f, 120, 16.5f, 10.5f, -63, 909, 1.0f, false},
};
static const size_t kNumCases = sizeof(kCases) / sizeof(kCases[0]);

// --- FrameSetup emulation (legacy c5bf994 lines 136-183) ---------------------

struct FrameGeometry {
  uint32_t out_w, out_h;
  float origin_x, origin_y;
  float shift_amount; // fabsf(raw) * resolution_scale
};

static FrameGeometry emulate_frame_setup(const Case &c) {
  FrameGeometry fg = {};
  const float shiftRaw = c.shift_raw;
  const float resolution_scale = c.resolution_scale;
  const float shiftAmount = fabsf(shiftRaw) * resolution_scale;
  fg.shift_amount = shiftAmount;
  if (shiftAmount < NO_EFFECT_THRESHOLD) {
    fg.out_w = c.in_w;
    fg.out_h = c.in_h;
    fg.origin_x = 0.0f;
    fg.origin_y = 0.0f;
    return fg;
  }
  int expansion =
      (int)ceilf(shiftAmount * EXPANSION_MULTIPLIER) + EXPANSION_MARGIN;
  expansion = expansion < MAX_EXPANSION ? expansion : MAX_EXPANSION;
  fg.out_w = c.in_w + (uint32_t)expansion * 2u;
  fg.out_h = c.in_h + (uint32_t)expansion * 2u;
  fg.origin_x = (float)expansion;
  fg.origin_y = (float)expansion;
  return fg;
}

// --- host-side parameter conversion (contract §6.1) ---------------------------

static AcParams host_convert(const Case &c, const FrameGeometry &fg) {
  AcParams p = {};
  p.shift_amount = fabsf(c.shift_raw) * c.resolution_scale;
  p.direction = (c.shift_raw >= 0.0f) ? 1 : -1;
  p.width = c.width_raw / 100.0f;
  p.num_slices = c.slices;
  p.anchor_x = c.anchor_x_raw < 0.0f
                   ? 0.0f
                   : (c.anchor_x_raw > (float)(c.in_w - 1)
                          ? (float)(c.in_w - 1)
                          : c.anchor_x_raw);
  p.anchor_y = c.anchor_y_raw < 0.0f
                   ? 0.0f
                   : (c.anchor_y_raw > (float)(c.in_h - 1)
                          ? (float)(c.in_h - 1)
                          : c.anchor_y_raw);
  p.angle_deg = (float)c.angle_deg;
  p.seed = c.seed;
  p.origin_x = fg.origin_x;
  p.origin_y = fg.origin_y;
  return p;
}

// --- helpers -----------------------------------------------------------------

static void write_all(const std::string &path, const void *data, size_t len) {
  FILE *f = fopen(path.c_str(), "wb");
  if (!f) {
    fprintf(stderr, "cannot open %s\n", path.c_str());
    exit(2);
  }
  if (fwrite(data, 1, len, f) != len) {
    fprintf(stderr, "short write %s\n", path.c_str());
    exit(2);
  }
  fclose(f);
}

static std::string f32_json(float v) {
  char buf[32];
  snprintf(buf, sizeof(buf), "%.9g", (double)v);
  return std::string(buf);
}

static int mkdirs(const std::string &dir) {
  std::string cmd = "mkdir -p '" + dir + "'";
  return system(cmd.c_str());
}

int main(int argc, char **argv) {
  const char *out_root = (argc > 1) ? argv[1] : "../verify/golden";
  std::string cases_dir = std::string(out_root) + "/cases";
  std::string rng_dir = std::string(out_root) + "/rng";
  mkdirs(cases_dir);
  mkdirs(rng_dir);

  std::string manifest_path = std::string(out_root) + "/manifest.json";
  FILE *mf = fopen(manifest_path.c_str(), "w");
  if (!mf) {
    fprintf(stderr, "cannot open %s\n", manifest_path.c_str());
    return 2;
  }

  const char *compiler =
#ifdef __GNUC__
      "g++";
#else
      "c++";
#endif
  fprintf(mf,
          "{\n"
          "  \"generated_by\": \"ref harness 1.0 (%s -O2 -fwrapv "
          "-ffp-contract=off)\",\n"
          "  \"baseline_sha\": \"%s\",\n"
          "  \"command\": \"make -C ref golden\",\n"
          "  \"pixel_layout\": \"AE SDK PF_Pixel/PF_Pixel16/PF_PixelFloat field "
          "order (alpha, red, green, blue), premultiplied\",\n"
          "  \"cases\": [\n",
          compiler, BASELINE_SHA);

  for (size_t ci = 0; ci < kNumCases; ci++) {
    const Case &c = kCases[ci];
    const size_t px = pixel_size_public(c.depth);
    const FrameGeometry fg = emulate_frame_setup(c);
    const size_t in_stride = (size_t)c.in_w * px + c.in_pad;
    const size_t out_stride = (size_t)fg.out_w * px + c.out_pad;
    const size_t in_len = in_stride * c.in_h;
    const size_t out_len = out_stride * fg.out_h;

    std::vector<uint8_t> in_buf(in_len);
    generate_input(in_buf.data(), in_stride, c.in_w, c.in_h, c.depth,
                   (uint32_t)ci);

    std::vector<uint8_t> out_a(out_len);
    std::vector<uint8_t> out_b(out_len);
    memset(out_a.data(), 0x5A, out_len);
    memset(out_b.data(), 0x5A, out_len);

    const AcParams params = host_convert(c, fg);
    const AcBuffer inb = {in_buf.data(), {c.in_w, c.in_h, in_stride}, c.depth};
    AcBuffer outb = {out_a.data(), {fg.out_w, fg.out_h, out_stride}, c.depth};

    AcStatus st = multislicer_ref_render_frame(&params, &inb, &outb);
    if (st != AcStatus_Ok) {
      fprintf(stderr, "case %s: render failed with %d\n", c.name, (int)st);
      return 3;
    }
    // second, independent render: iteration-variance evidence
    AcBuffer outb2 = {out_b.data(), {fg.out_w, fg.out_h, out_stride}, c.depth};
    st = multislicer_ref_render_frame(&params, &inb, &outb2);
    if (st != AcStatus_Ok) {
      fprintf(stderr, "case %s: second render failed with %d\n", c.name,
              (int)st);
      return 3;
    }
    const int iteration_variance = memcmp(out_a.data(), out_b.data(), out_len);

    const std::string cdir = cases_dir + "/" + c.name;
    mkdirs(cdir);
    const std::string in_path = cdir + "/input.raw";
    const std::string exp_path = cdir + "/expected.raw";
    write_all(in_path, in_buf.data(), in_len);
    write_all(exp_path, out_a.data(), out_len);

    char sha_in[65], sha_exp[65];
    sha256_hex(in_buf.data(), in_len, sha_in);
    sha256_hex(out_a.data(), out_len, sha_exp);

    // M-1 negative example: legacy iterate row-range render + its residual
    std::string legacy_rel;
    char sha_legacy[65] = {0};
    if (c.legacy_range_dump) {
      std::vector<uint8_t> out_legacy(out_len);
      memset(out_legacy.data(), 0x5A, out_len);
      const long legacy_rows =
          (long)fg.out_w < (long)fg.out_h ? (long)fg.out_w : (long)fg.out_h;
      AcBuffer outbL = {out_legacy.data(), {fg.out_w, fg.out_h, out_stride}, c.depth};
      st = multislicer_ref_render_frame_rows(&params, &inb, &outbL, legacy_rows);
      if (st != AcStatus_Ok) {
        fprintf(stderr, "case %s: legacy-range render failed with %d\n", c.name,
                (int)st);
        return 3;
      }
      const std::string leg_path = cdir + "/legacy_range.raw";
      write_all(leg_path, out_legacy.data(), out_len);
      sha256_hex(out_legacy.data(), out_len, sha_legacy);
      legacy_rel = std::string("cases/") + c.name + "/legacy_range.raw";
    }

    fprintf(mf,
            "    {\n"
            "      \"case\": \"%s\",\n"
            "      \"depth\": %u,\n"
            "      \"in_width\": %u, \"in_height\": %u, \"in_stride\": %zu,\n"
            "      \"out_width\": %u, \"out_height\": %u, \"out_stride\": %zu,\n"
            "      \"origin_x\": %s, \"origin_y\": %s,\n"
            "      \"iteration_variance\": %d,\n"
            "      \"params\": { \"shift_raw\": %s, \"width_raw\": %s, "
            "\"slices\": %d, \"anchor_x_raw\": %s, \"anchor_y_raw\": %s, "
            "\"angle_deg\": %d, \"seed\": %d, \"resolution_scale\": %s },\n"
            "      \"ffi_params\": { \"shift_amount\": %s, \"direction\": %d, "
            "\"width\": %s, \"num_slices\": %d, \"anchor_x\": %s, "
            "\"anchor_y\": %s, \"angle_deg\": %s, \"seed\": %d, "
            "\"origin_x\": %s, \"origin_y\": %s },\n"
            "      \"input\": \"cases/%s/input.raw\",\n"
            "      \"expected\": \"cases/%s/expected.raw\",\n"
            "      \"sha256_input\": \"%s\",\n"
            "      \"sha256_expected\": \"%s\",\n"
            "      \"legacy_range\": \"%s\",\n"
            "      \"sha256_legacy_range\": \"%s\"\n"
            "    }%s\n",
            c.name, (unsigned)c.depth, c.in_w, c.in_h, in_stride, fg.out_w,
            fg.out_h, out_stride, f32_json(fg.origin_x).c_str(),
            f32_json(fg.origin_y).c_str(), iteration_variance,
            f32_json(c.shift_raw).c_str(), f32_json(c.width_raw).c_str(),
            c.slices, f32_json(c.anchor_x_raw).c_str(),
            f32_json(c.anchor_y_raw).c_str(), c.angle_deg, c.seed,
            f32_json(c.resolution_scale).c_str(), f32_json(params.shift_amount).c_str(),
            params.direction, f32_json(params.width).c_str(), params.num_slices,
            f32_json(params.anchor_x).c_str(), f32_json(params.anchor_y).c_str(),
            f32_json(params.angle_deg).c_str(), params.seed,
            f32_json(params.origin_x).c_str(), f32_json(params.origin_y).c_str(),
            c.name, c.name, sha_in, sha_exp, legacy_rel.c_str(), sha_legacy,
            (ci + 1 < kNumCases) ? "," : "");
  }
  fprintf(mf, "  ]\n}\n");
  fclose(mf);

  // --- RNG bit-exactness fixture: GetRandomValue over a dense seed/index grid.
  {
    std::vector<float> table;
    table.reserve((size_t)101 * 2049);
    for (int32_t seed = 0; seed <= 100; seed++) {
      for (int32_t idx = 0; idx <= 2048; idx++) {
        table.push_back(ref_GetRandomValue(seed, idx));
      }
    }
    write_all(rng_dir + "/rng_ref.bin", table.data(),
              table.size() * sizeof(float));
  }
  // --- angle fixture: angleRad (double-literal path) + cosf/sinf per degree.
  {
    std::vector<float> table;
    table.reserve((size_t)2161 * 3);
    for (int deg = -1080; deg <= 1080; deg++) {
      const float rad = (float)deg * PF_RAD_PER_DEGREE;
      table.push_back(rad);
      table.push_back(cosf(rad));
      table.push_back(sinf(rad));
    }
    write_all(rng_dir + "/angles_ref.bin", table.data(),
              table.size() * sizeof(float));
  }

  printf("golden written to %s (%zu cases)\n", out_root, kNumCases);
  return 0;
}
