// Reference-side implementation of the MultiSlicer render ABI over the
// VERBATIM legacy kernel (ref/multislicer_kernel.inc, extracted from
// MultiSlicer.cpp @ c5bf994 — see ref/extract_kernel.sh).
//
// This file provides:
//   1. the verbatim legacy kernel for 8/16bpp (unchanged),
//   2. a depth-32 EXTENSION instance (not legacy code — the legacy plugin
//      never receives 32bpp; see docs/spec/render-core-contract.md §6.6),
//   3. `multislicer_ref_render_frame`: the same C ABI the Rust core
//      exposes (core/render-ffi/include/multislicer_render.h), used by the
//      golden generator and by the criterion bench (old vs new).
//
// Suite-call substitutions applied to the legacy Render() orchestration
// (the extracted kernel functions themselves are unchanged) are listed in
// ref/README.md.

#include "ae_stub/ae_types.h"

#include "multislicer_render.h" // core/render-ffi/include (shared ABI)

#include "ae_stub/kernel_defs.inc"    // verbatim constants + structs (MultiSlicer.h)
#include "multislicer_kernel.inc"     // verbatim kernel functions (MultiSlicer.cpp)

#include <cmath>
#include <cstdlib>
#include <cstring>

// ---------------------------------------------------------------------------
// Depth-32 EXTENSION instance (NOT legacy code).
//
// The legacy plugin does not declare PF_OutFlag2_FLOAT_COLOR_AWARE, so AE
// never hands it a 32bpp world; there is no legacy 32bpp behavior to
// preserve. The extension semantics are defined in
// docs/spec/render-core-contract.md §6.6 and are the same as the 8/16
// template with exactly one modification:
//
//   MOD-1: `out->alpha = CLAMP(accumA, 0.0f, 1.0f);`
//          (verbatim template: `CLAMP(accumA + 0.5f, 0.0f, maxC)` then cast;
//           the +0.5f is rounding-to-nearest for integer channel scales and
//           would bias float alpha by half — it is intentionally dropped.)
//
// Everything else is a line-for-line copy of ProcessMultiSliceT plus a
// PF_Pixel32 sampler mirroring SampleSourcePixel8/16.
// ---------------------------------------------------------------------------

static PF_Pixel32 SampleSourcePixel32(float srcX, float srcY,
                                      const SliceContext *ctx) {
  PF_Pixel32 result = {0, 0, 0, 0};

  A_long x = static_cast<A_long>(srcX + SAMPLE_ROUND_OFFSET);
  A_long y = static_cast<A_long>(srcY + SAMPLE_ROUND_OFFSET);

  if (x < 0 || x >= ctx->width || y < 0 || y >= ctx->height) {
    return result;
  }

  PF_Pixel32 *p = reinterpret_cast<PF_Pixel32 *>(
      reinterpret_cast<char *>(ctx->srcData) + y * ctx->rowbytes +
      x * static_cast<A_long>(sizeof(PF_Pixel32)));

  return *p;
}

static PF_Err ProcessMultiSlice32(void *refcon, A_long x, A_long y,
                                  PF_Pixel32 *in, PF_Pixel32 *out) {
  (void)in;
  PF_Err err = PF_Err_NONE;
  const SliceContext *ctx = reinterpret_cast<const SliceContext *>(refcon);

  if (!ctx || ctx->numSlices <= 0) {
    out->alpha = out->red = out->green = out->blue = 0;
    return err;
  }

  float worldX = static_cast<float>(x) - ctx->output_origin_x;
  float worldY = static_cast<float>(y) - ctx->output_origin_y;
  float sliceX = worldX;
  float sliceY = worldY;
  RotatePoint(ctx->centerX, ctx->centerY, sliceX, sliceY, ctx->angleCos,
              -ctx->angleSin);

  const A_long idx = FindSliceIndex(ctx, sliceX);
  if (idx < 0) {
    out->alpha = out->red = out->green = out->blue = 0;
    return err;
  }

  float accumA = 0.0f;
  PF_Pixel32 bestPixel = {0, 0, 0, 0};
  float maxCoverage = -1.0f;

  auto accumulateSlice = [&](A_long sliceIdx) {
    if (sliceIdx < 0 || sliceIdx >= ctx->numSlices)
      return;

    const SliceSegment &seg = ctx->segments[sliceIdx];

    float coverage = 1.0f;
    constexpr float feather = DEFAULT_FEATHER;

    if (sliceX < seg.visibleStart - feather ||
        sliceX > seg.visibleEnd + feather) {
      return;
    } else if (sliceX < seg.visibleStart + feather) {
      coverage = (sliceX - (seg.visibleStart - feather)) / FEATHER_SOFT_EDGE;
    } else if (sliceX > seg.visibleEnd - feather) {
      coverage = ((seg.visibleEnd + feather) - sliceX) / FEATHER_SOFT_EDGE;
    }

    if (coverage <= COVERAGE_THRESHOLD)
      return;

    float srcX = 0.0f, srcY = 0.0f;
    ComputeShiftedSourceCoords(ctx, seg, worldX, worldY, srcX, srcY);
    PF_Pixel32 p = SampleSourcePixel32(srcX, srcY, ctx);

    accumA += static_cast<float>(p.alpha) * coverage;

    bool currentIsOpaque = (p.alpha > 0);
    bool bestIsOpaque = (bestPixel.alpha > 0);

    if (currentIsOpaque && !bestIsOpaque) {
      maxCoverage = coverage;
      bestPixel = p;
    } else if (currentIsOpaque == bestIsOpaque) {
      if (coverage > maxCoverage) {
        maxCoverage = coverage;
        bestPixel = p;
      }
    }
  };

  accumulateSlice(idx);
  accumulateSlice(idx - 1);
  accumulateSlice(idx + 1);

  const float maxC = 1.0f;
  // MOD-1 (see header comment of this extension): no +0.5f rounding.
  out->alpha = CLAMP(accumA, 0.0f, maxC);
  out->red = bestPixel.red;
  out->green = bestPixel.green;
  out->blue = bestPixel.blue;

  return err;
}

static PF_Err Iterate32Callback(void *refcon, A_long x, A_long y,
                               PF_Pixel32 *in, PF_Pixel32 *out) {
  return ProcessMultiSlice32(refcon, x, y, in, out);
}

// ---------------------------------------------------------------------------
// ABI entry: same contract as the Rust multislicer_render_frame, but the
// pixel math is the VERBATIM legacy kernel.
// ---------------------------------------------------------------------------

static size_t pixel_size(uint8_t depth) {
  switch (depth) {
  case 8:
    return sizeof(PF_Pixel);
  case 16:
    return sizeof(PF_Pixel16);
  case 32:
    return sizeof(PF_Pixel32);
  default:
    return 0;
  }
}

// Row-limited variant used by the golden generator to record the LEGACY
// iterate row-range semantics (contract §8.1, known defect M-1): the legacy
// Render passed `outputP->width` as the iterate row range, so on tall
// outputs (out_h > out_w) the rows at and above the width were never
// rendered. Pass `row_limit = min(height, width)` to reproduce that; pass
// the full height for the fixed behavior.
extern "C" AcStatus multislicer_ref_render_frame_rows(const AcParams *params,
                                                      const AcBuffer *input,
                                                      AcBuffer *output,
                                                      long row_limit) {
  if (params == nullptr || input == nullptr || output == nullptr ||
      input->ptr == nullptr || output->ptr == nullptr) {
    return AcStatus_NullArgument;
  }
  const size_t px = pixel_size(input->depth);
  if (px == 0 || input->depth != output->depth) {
    return AcStatus_UnsupportedDepth;
  }
  if (input->geom.width == 0 || input->geom.height == 0 ||
      output->geom.width == 0 || output->geom.height == 0) {
    return AcStatus_InvalidGeometry;
  }
  if (input->geom.row_bytes < (size_t)input->geom.width * px ||
      output->geom.row_bytes < (size_t)output->geom.width * px) {
    return AcStatus_BufferTooSmall;
  }
  if (input->ptr == output->ptr) {
    return AcStatus_Aliased;
  }

  const A_long imageWidth = (A_long)input->geom.width;
  const A_long imageHeight = (A_long)input->geom.height;

  // --- context preparation: legacy Render() math (c5bf994 lines 648-782),
  // --- with the AE suite calls replaced (see ref/README.md).
  const float width = params->width;
  const A_long numSlices = params->num_slices;
  const float shiftDirection = (params->direction >= 0) ? 1.0f : -1.0f;

  // anchor clamping is a host-layer duty (contract §6.1); the shim consumes
  // the already-clamped values exactly as the Rust core does.
  const float centerX = params->anchor_x;
  const float centerY = params->anchor_y;

  const float angleRad = (float)params->angle_deg * PF_RAD_PER_DEGREE;
  const float angleCos = cosf(angleRad);
  const float angleSin = sinf(angleRad);

  const float sliceLength =
      2.0f * sqrtf(static_cast<float>(imageWidth * imageWidth +
                                      imageHeight * imageHeight));

  SliceSegment *segments =
      (SliceSegment *)malloc((size_t)numSlices * sizeof(SliceSegment));
  float *divPoints = (float *)malloc(((size_t)numSlices + 1) * sizeof(float));
  if (segments == nullptr || divPoints == nullptr) {
    free(segments);
    free(divPoints);
    return AcStatus_Internal;
  }

  CalculateDivisionPoints(params->seed, numSlices, sliceLength, divPoints);
  InitializeSliceSegments(params->seed, numSlices, width, shiftDirection,
                          divPoints, segments);

  SliceContext context = {};
  context.srcData = input->ptr;
  context.rowbytes = (A_long)input->geom.row_bytes;
  context.width = imageWidth;
  context.height = imageHeight;
  context.centerX = centerX;
  context.centerY = centerY;
  context.angleCos = angleCos;
  context.angleSin = angleSin;
  context.shiftDirX = -angleSin;
  context.shiftDirY = angleCos;
  context.shiftAmount = params->shift_amount;
  context.numSlices = numSlices;
  context.segments = segments;
  context.pixelSpan = 1.0f; // unused by the kernel (contract §6.1)
  context.output_origin_x = params->origin_x;
  context.output_origin_y = params->origin_y;

  const A_long outW = (A_long)output->geom.width;
  const A_long outH = (A_long)output->geom.height;
  const size_t rowBytes = output->geom.row_bytes;
  const A_long rowLimit = (row_limit < outH) ? row_limit : outH;

  for (A_long y = 0; y < rowLimit; y++) {
    for (A_long x = 0; x < outW; x++) {
      char *row = reinterpret_cast<char *>(output->ptr) + (size_t)y * rowBytes;
      switch (input->depth) {
      case 8: {
        PF_Pixel *dst = reinterpret_cast<PF_Pixel *>(row) + x;
        Iterate8Callback(&context, x, y, nullptr, dst);
        break;
      }
      case 16: {
        PF_Pixel16 *dst = reinterpret_cast<PF_Pixel16 *>(row) + x;
        Iterate16Callback(&context, x, y, nullptr, dst);
        break;
      }
      default: {
        PF_Pixel32 *dst = reinterpret_cast<PF_Pixel32 *>(row) + x;
        Iterate32Callback(&context, x, y, nullptr, dst);
        break;
      }
      }
    }
  }

  free(segments);
  free(divPoints);
  return AcStatus_Ok;
}

// Full-range render (the candidate behavior: every output row).
extern "C" AcStatus multislicer_ref_render_frame(const AcParams *params,
                                                const AcBuffer *input,
                                                AcBuffer *output) {
  return multislicer_ref_render_frame_rows(
      params, input, output, (long)output->geom.height);
}

// Exposed for the golden generator's RNG fixture (harness.cpp): the VERBATIM
// legacy GetRandomValue, unchanged.
extern "C" float ref_GetRandomValue(int32_t seed, int32_t index) {
  return GetRandomValue(seed, index);
}
