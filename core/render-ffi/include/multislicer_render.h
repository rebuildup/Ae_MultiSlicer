#ifndef MULTISLICER_RENDER_H
#define MULTISLICER_RENDER_H

/* C ABI of the MultiSlicer Rust render core (core/render-ffi).
 *
 * This is the single source of truth for the ABI layout. The C++ host layer
 * (MultiSlicer.cpp) and the reference harness (ref/) both include this
 * header, so a signature drift between the host and the Rust core is a
 * compile error instead of a silent mismatch.
 *
 * Buffer pixel layout is AE-native and swizzle-free: the physical memory
 * order equals the AE SDK PF_Pixel / PF_Pixel16 / PF_PixelFloat struct
 * field order (alpha, red, green, blue). The depth codes name logical
 * premultiplied 4-channel data; the host passes the AE buffer pointer as
 *-is. 16bpc channels use the AE 0..32768 scale. (Cross-product ruling on
 * channel order: AE-native order, no swizzle, bit-compatible.)
 *
 * See docs/spec/render-core-contract.md for the full contract.
 */

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

enum AcStatus {
  AcStatus_Ok = 0,
  AcStatus_NullArgument = 1,
  AcStatus_InvalidGeometry = 2,
  AcStatus_BufferTooSmall = 3,
  AcStatus_UnsupportedDepth = 4,
  AcStatus_Misaligned = 5,
  AcStatus_Aliased = 6,
  AcStatus_Overflow = 7,
  AcStatus_Panic = 8,
  AcStatus_Internal = 9
};

typedef struct AcGeometry {
  uint32_t width;
  uint32_t height;
  size_t row_bytes; /* >= width * pixel_size; padding preserved */
} AcGeometry;

typedef struct AcBuffer {
  uint8_t *ptr;
  AcGeometry geom;
  uint8_t depth; /* 8 / 16 / 32 */
} AcBuffer;

/* Product-specific parameters. All host-side unit conversion (fixed-point
 * >> 16, /100 width scaling, downsample math, anchor clamping) stays in the
 * C++ host layer; the values here are the ones the legacy kernel consumed
 * (docs/spec/render-core-contract.md §6.1). */
typedef struct AcParams {
  float shift_amount; /* fabsf(raw) * resolution_scale, >= 0 */
  int32_t direction;  /* sign of the raw shift: +1 / -1 */
  float width;        /* raw / 100.0f */
  int32_t num_slices; /* 1..1000 (validated by the host) */
  float anchor_x;    /* fixed / 65536.0f clamped to [0, in_width-1] */
  float anchor_y;    /* fixed / 65536.0f clamped to [0, in_height-1] */
  float angle_deg;   /* (float)(u.ad.value >> 16): whole degrees */
  int32_t seed;      /* 0..10000 */
  float origin_x;    /* (float)in_data->output_origin_x */
  float origin_y;    /* (float)in_data->output_origin_y */
} AcParams;

/* Renders one frame. `err`, when non-null, always receives the same status
 * as the return value. Never unwinds or aborts across the boundary. */
AcStatus multislicer_render_frame(const AcParams *params, const AcBuffer *input,
                                  AcBuffer *output, AcStatus *err);

#ifdef __cplusplus
}
#endif

#endif /* MULTISLICER_RENDER_H */
