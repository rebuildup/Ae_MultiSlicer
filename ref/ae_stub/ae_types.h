#pragma once

// Minimal AE SDK type stubs for the reference harness (ref/ only).
//
// NOT the real SDK. Every value here was checked against the public
// After Effects SDK definitions used by the legacy build (see
// docs/spec/render-core-contract.md §3, §6):
//   - A_long is a 32-bit signed integer on all platforms.
//   - PF_Pixel / PF_Pixel16 / PF_PixelFloat field order is
//     (alpha, red, green, blue).
//   - PF_MAX_CHAN16 is 32768 (AE 16bpc channel scale).
//   - PF_RAD_PER_DEGREE is a *double* literal (0.01745329251994329576);
//     the legacy kernel's `(float)deg * PF_RAD_PER_DEGREE` therefore
//     multiplies in double precision and rounds once on assignment.
//
// Substituted symbols (suite calls that the legacy kernel never makes in the
// extracted region) are listed in ref/README.md.

#include <math.h>
#include <stddef.h>
#include <stdint.h>

// MIN/MAX as provided by the AE SDK headers the legacy build included.
#ifndef MIN
#define MIN(a, b) ((a) < (b) ? (a) : (b))
#endif
#ifndef MAX
#define MAX(a, b) ((a) > (b) ? (a) : (b))
#endif

typedef int32_t A_long;
typedef uint32_t A_u_long;
typedef uint8_t A_u_char;
typedef uint16_t A_u_short;
typedef char A_char;
typedef int32_t PF_Fixed;
typedef float A_FpShort;

typedef enum {
  PF_Err_NONE = 0,
  PF_Err_OUT_OF_MEMORY = 4,
  PF_Err_BAD_CALLBACK_PARAM = 6,
  PF_Err_UNRECOGNIZED_PARAM_TYPE = 8,
  PF_Err_INTERNAL = 100
} PF_Err;

#define PF_MAX_CHAN8 255
#define PF_MAX_CHAN16 32768
#define PF_RAD_PER_DEGREE 0.01745329251994329576 /* double literal (AE_EffectCB.h) */

typedef struct {
  A_u_char alpha, red, green, blue;
} PF_Pixel, PF_Pixel8;

typedef struct {
  A_u_short alpha, red, green, blue;
} PF_Pixel16;

typedef struct {
  A_FpShort alpha, red, green, blue;
} PF_PixelFloat, PF_Pixel32;

typedef struct {
  A_long num;
  A_long den;
} PF_RationalScale;
