/*******************************************************************/
/*                                                                 */
/*                      ADOBE CONFIDENTIAL                         */
/*                   _ _ _ _ _ _ _ _ _ _ _ _ _                     */
/*                                                                 */
/* Copyright 2007-2023 Adobe Inc.                                  */
/* All Rights Reserved.                                            */
/*                                                                 */
/* NOTICE:  All information contained herein is, and remains the   */
/* property of Adobe Inc. and its suppliers, if                    */
/* any.  The intellectual and technical concepts contained         */
/* herein are proprietary to Adobe Inc. and its                    */
/* suppliers and may be covered by U.S. and Foreign Patents,       */
/* patents in process, and are protected by trade secret or        */
/* copyright law.  Dissemination of this information or            */
/* reproduction of this material is strictly forbidden unless      */
/* prior written permission is obtained from Adobe Inc.            */
/* Incorporated.                                                   */
/*                                                                 */
/*******************************************************************/

/*  MultiSlicer.cpp

    This plugin slices an image into multiple parts with customizable
   properties. It allows random division and shifting in random directions.

    Revision History

    Version     Change                                              Engineer
   Date
    =======     ======                                              ========
   ====== 1.0         Initial implementation                                  rebuildup   02/01/2026

*/

#include "MultiSlicer.h"
// Shared C ABI of the Rust render core (single source of truth for the
// host<->core signature; also used by ref/ and the benches).
#include "crates/render-ffi/ac_abi.h"
#include <math.h>
#include <stdlib.h>
#include <limits.h>


// CRITICAL FIX: Add check for scale.num == 0 to prevent division issues
static inline float GetDownscaleFactor(const PF_RationalScale &scale) {
  if (scale.den == 0 || scale.num == 0) {
    return 1.0f;
  }

  float value = static_cast<float>(scale.num) / static_cast<float>(scale.den);
  return (value > 0.0f) ? value : 1.0f;
}

static PF_Err About(PF_InData *in_data, PF_OutData *out_data,
                    PF_ParamDef *params[], PF_LayerDef *output) {
  AEGP_SuiteHandler suites(in_data->pica_basicP);

  // FIX for SDK 25.6: Use sprintf instead of snprintf (snprintf not available in ANSICallbacksSuite1)
  suites.ANSICallbacksSuite1()->sprintf(out_data->return_msg,
                                         "%s v%d.%d\r%s",
                                         STR(StrID_Name), MAJOR_VERSION,
                                         MINOR_VERSION, STR(StrID_Description));
  return PF_Err_NONE;
}

static PF_Err GlobalSetup(PF_InData *in_data, PF_OutData *out_data,
                          PF_ParamDef *params[], PF_LayerDef *output) {
  out_data->my_version = PF_VERSION(MAJOR_VERSION, MINOR_VERSION, BUG_VERSION,
                                    STAGE_VERSION, BUILD_VERSION);

  // Support 16-bit, pixel-independent, and buffer expansion for out-of-bounds rendering
  // CRITICAL FIX: Match PiPL flags (0x06000602)
  out_data->out_flags = PF_OutFlag_DEEP_COLOR_AWARE |
                        PF_OutFlag_PIX_INDEPENDENT |
                        PF_OutFlag_I_EXPAND_BUFFER |
                        PF_OutFlag_SEND_UPDATE_PARAMS_UI |
                        PF_OutFlag_WIDE_TIME_INPUT;

  // Enable Multi-Frame Rendering support
  out_data->out_flags2 = PF_OutFlag2_SUPPORTS_THREADED_RENDERING;

  return PF_Err_NONE;
}
static PF_Err ParamsSetup(PF_InData *in_data, PF_OutData *out_data,
                          PF_ParamDef *params[], PF_LayerDef *output) {
  PF_Err err = PF_Err_NONE;
  PF_ParamDef def;

  AEFX_CLR_STRUCT(def);

  // Shift parameter - controls how much the slices move, in pixels
  PF_ADD_FLOAT_SLIDERX(STR(StrID_Shift_Param_Name), -10000, 10000, -500, 500, 0,
                       PF_Precision_INTEGER, 0, 0, SHIFT_DISK_ID);

  // Width parameter - controls the display width of split image from 0-100%
  AEFX_CLR_STRUCT(def);
  PF_ADD_FLOAT_SLIDERX(STR(StrID_Width_Param_Name), 0, 100, 0, 100, 100,
                       PF_Precision_TENTHS, 0, 0, WIDTH_DISK_ID);

  // Number of slices parameter
  AEFX_CLR_STRUCT(def);
  PF_ADD_SLIDER(STR(StrID_Slices_Param_Name), 1, 1000, 1, 50, 10,
                SLICES_DISK_ID);

  // Anchor Point - center point for rotation
  AEFX_CLR_STRUCT(def);
  PF_ADD_POINT("Anchor Point", MULTISLICER_ANCHOR_X_DFLT,
               MULTISLICER_ANCHOR_Y_DFLT, FALSE, ANCHOR_POINT_DISK_ID);

  // Angle parameter - determines the direction of slicing
  // NOTE: This angle is ABSOLUTE (not relative to Anchor Point)
  // - 0° = horizontal slices
  // - 90° = vertical slices
  // The slices rotate around the Anchor Point, but the slice direction is fixed
  // by this angle
  AEFX_CLR_STRUCT(def);
  PF_ADD_ANGLE(STR(StrID_Angle_Param_Name), MULTISLICER_ANGLE_DFLT,
               ANGLE_DISK_ID);

  // Seed for randomness
  AEFX_CLR_STRUCT(def);
  PF_ADD_SLIDER(STR(StrID_Seed_Param_Name), 0, 10000, 0, 500, 0, SEED_DISK_ID);

  out_data->num_params = MULTISLICER_NUM_PARAMS;

  return err;
}

// FrameSetup: expand output buffer based on shift amount
static PF_Err FrameSetup(PF_InData *in_data, PF_OutData *out_data,
                         PF_ParamDef *params[], PF_LayerDef *output) {
  PF_Err err = PF_Err_NONE;

  // Get input dimensions
  PF_LayerDef *input = &params[MULTISLICER_INPUT]->u.ld;
  const int input_width = input->width;
  const int input_height = input->height;

  if (input_width <= 0 || input_height <= 0) {
    return PF_Err_NONE;
  }

  // Get shift parameter
  float shiftRaw = params[MULTISLICER_SHIFT]->u.fs_d.value;

  // Downsample adjustment
  float downscale_x = GetDownscaleFactor(in_data->downsample_x);
  float downscale_y = GetDownscaleFactor(in_data->downsample_y);
  float resolution_scale = MIN(downscale_x, downscale_y);
  float shiftAmount = fabsf(shiftRaw) * resolution_scale;

  // If no shift, no expansion needed
  if (shiftAmount < NO_EFFECT_THRESHOLD) {
    return PF_Err_NONE;
  }

  // Calculate expansion needed (shift can occur in any direction)
  // Use maximum possible shift with some margin
  // CRITICAL FIX #5: Check for integer overflow before setting dimensions
  int expansion = static_cast<int>(ceilf(shiftAmount * EXPANSION_MULTIPLIER)) + EXPANSION_MARGIN;
  expansion = MIN(expansion, MAX_EXPANSION);

  // Check for integer overflow before setting dimensions
  if (input_width > INT_MAX - expansion * 2 || input_height > INT_MAX - expansion * 2) {
    // Skip expansion on overflow to prevent undefined behavior
    return PF_Err_NONE;
  }

  // Set output dimensions and origin
  out_data->width = input_width + expansion * 2;
  out_data->height = input_height + expansion * 2;
  // CRITICAL FIX: Clamp expansion to SHRT_MAX to prevent short overflow
  out_data->origin.h = static_cast<short>(MIN(expansion, SHRT_MAX));
  out_data->origin.v = static_cast<short>(MIN(expansion, SHRT_MAX));

  return err;
}

// =============================================================================
// Main render function - thin host layer: SDK calls, resource lifetimes and
// parameter unit conversion stay here; the pixel math lives in the Rust
// render core (crates/render-ffi, C ABI per docs/render-core-contract.md).
// =============================================================================

static PF_Err Render(PF_InData *in_data, PF_OutData *out_data,
                     PF_ParamDef *params[], PF_LayerDef *output) {
  PF_Err err = PF_Err_NONE;
  AEGP_SuiteHandler suites(in_data->pica_basicP);

  // Validate input parameters to prevent NULL pointer dereference
  if (!params || !params[MULTISLICER_INPUT]) {
    return PF_Err_BAD_CALLBACK_PARAM;
  }
  PF_EffectWorld *inputP = &params[MULTISLICER_INPUT]->u.ld;
  if (!inputP || !inputP->data || inputP->width <= 0 || inputP->height <= 0) {
    return PF_Err_BAD_CALLBACK_PARAM;
  }
  PF_EffectWorld *outputP = output;
  if (!outputP || !outputP->data) {
    return PF_Err_BAD_CALLBACK_PARAM;
  }

  // FPU Context Set/Restore for synthetic render with NULL check.
  // Declared before any goto (C2362 discipline, kept from the legacy build).
#if PF_WANTED_SYNTHETIC_RENDER
  PF_FPUContextData fpuContext;
  if (suites.FPUSuite1()) {
    suites.FPUSuite1()->FPU_CONTEXT_SET(&fpuContext);
  }
#endif

  // All declarations precede the early-exit goto (C2362 discipline).
  float shiftRaw;
  float width;
  A_long numSlices;
  PF_Fixed anchor_x;
  PF_Fixed anchor_y;
  A_long angle_long;
  A_long seed;
  float downscale_x;
  float downscale_y;
  float resolution_scale;
  float shiftAmount;
  bool isNoShiftEffect;
  bool isFullWidth;
  bool isSingleSlice;
  float centerX;
  float centerY;
  AcParams ac_params;
  AcBuffer ac_input;
  AcBuffer ac_output;
  AcStatus ac_status;
  uint8_t depth;

  // Extract parameters (unchanged from the legacy build)
  shiftRaw = params[MULTISLICER_SHIFT]->u.fs_d.value;
  width = params[MULTISLICER_WIDTH]->u.fs_d.value / 100.0f;
  numSlices = params[MULTISLICER_SLICES]->u.sd.value;
  anchor_x = params[MULTISLICER_ANCHOR_POINT]->u.td.x_value;
  anchor_y = params[MULTISLICER_ANCHOR_POINT]->u.td.y_value;
  angle_long = params[MULTISLICER_ANGLE]->u.ad.value >> 16;
  seed = params[MULTISLICER_SEED]->u.sd.value;

  // Validate numSlices to prevent integer overflow
  if (numSlices > 1000 || numSlices < 1) {
    return PF_Err_UNRECOGNIZED_PARAM_TYPE;
  }

  downscale_x = GetDownscaleFactor(in_data->downsample_x);
  downscale_y = GetDownscaleFactor(in_data->downsample_y);
  resolution_scale = MIN(downscale_x, downscale_y);
  shiftAmount = fabsf(shiftRaw) * resolution_scale;

  // Early exit conditions for no-op cases (host-owned path)
  isNoShiftEffect = (shiftAmount < NO_EFFECT_THRESHOLD);
  isFullWidth = (fabsf(width - FULL_WIDTH_THRESHOLD) < WIDTH_TOLERANCE);
  isSingleSlice = (numSlices <= 1);

  if ((isNoShiftEffect && isFullWidth) || isSingleSlice) {
    err = suites.WorldTransformSuite1()->copy_hq(in_data->effect_ref, inputP,
                                                  output, NULL, NULL);
    ERR(err);
    goto render_cleanup;
  }

  // Anchor point in pixel coordinates, clamped to the layer extent
  // (contract S6.1: host-side unit conversion)
  centerX = static_cast<float>(anchor_x) / FIXED_POINT_SCALE;
  centerY = static_cast<float>(anchor_y) / FIXED_POINT_SCALE;
  centerX = MAX(0.0f, MIN(centerX, static_cast<float>(inputP->width - 1)));
  centerY = MAX(0.0f, MIN(centerY, static_cast<float>(inputP->height - 1)));

  // Unit-converted kernel parameters (docs/render-core-contract.md)
  ac_params.shift_amount = shiftAmount;
  ac_params.direction = (shiftRaw >= 0.0f) ? 1 : -1;
  ac_params.width = width;
  ac_params.num_slices = numSlices;
  ac_params.anchor_x = centerX;
  ac_params.anchor_y = centerY;
  ac_params.angle_deg = static_cast<float>(angle_long);
  ac_params.seed = seed;
  ac_params.origin_x = static_cast<float>(in_data->output_origin_x);
  ac_params.origin_y = static_cast<float>(in_data->output_origin_y);

  // Depth mapping: DEEP world -> 16bpp, otherwise 8bpp (contract S3)
  depth = PF_WORLD_IS_DEEP(inputP) ? 16 : 8;

  ac_input.ptr = reinterpret_cast<uint8_t *>(inputP->data);
  ac_input.geom.width = static_cast<uint32_t>(inputP->width);
  ac_input.geom.height = static_cast<uint32_t>(inputP->height);
  ac_input.geom.row_bytes = static_cast<size_t>(inputP->rowbytes);
  ac_input.depth = depth;

  ac_output.ptr = reinterpret_cast<uint8_t *>(outputP->data);
  ac_output.geom.width = static_cast<uint32_t>(outputP->width);
  ac_output.geom.height = static_cast<uint32_t>(outputP->height);
  ac_output.geom.row_bytes = static_cast<size_t>(outputP->rowbytes);
  ac_output.depth = depth;

  // Pixel processing happens in the Rust render core behind the C ABI.
  ac_status = multislicer_render_frame(&ac_params, &ac_input, &ac_output, NULL);
  if (ac_status != AcStatus_Ok) {
    // Status -> PF_Err mapping (contract S5): buffer/geometry problems are
    // resource failures; anything else is an internal failure.
    err = (ac_status == AcStatus_BufferTooSmall || ac_status == AcStatus_Overflow ||
           ac_status == AcStatus_InvalidGeometry || ac_status == AcStatus_NullArgument)
              ? PF_Err_OUT_OF_MEMORY
              : PF_Err_INTERNAL_STRUCT_DAMAGED;
  }

render_cleanup:
#if PF_WANTED_SYNTHETIC_RENDER
  if (suites.FPUSuite1()) {
    suites.FPUSuite1()->FPU_CONTEXT_RESTORE(&fpuContext);
  }
#endif

  return err;
}

extern "C" DllExport PF_Err PluginDataEntryFunction2(
    PF_PluginDataPtr inPtr, PF_PluginDataCB2 inPluginDataCallBackPtr,
    SPBasicSuite *inSPBasicSuitePtr, const char *inHostName,
    const char *inHostVersion) {
  PF_Err result = PF_Err_INVALID_CALLBACK;

  result = PF_REGISTER_EFFECT_EXT2(
      inPtr, inPluginDataCallBackPtr,
      "MultiSlicer",                                  // Name
      "361do MultiSlicer",                            // Match Name
      "361do_plugins",                                // Category
      AE_RESERVED_INFO,                               // Reserved Info
      "EffectMain",                                   // Entry point
      "https://github.com/rebuildup/Ae_MultiSlicer"); // support URL

  return result;
}

extern "C" DllExport PF_Err EffectMain(PF_Cmd cmd, PF_InData *in_data,
                                       PF_OutData *out_data,
                                       PF_ParamDef *params[],
                                       PF_LayerDef *output, void *extra) {
  PF_Err err = PF_Err_NONE;

  switch (cmd) {
  case PF_Cmd_ABOUT:
    err = About(in_data, out_data, params, output);
    break;

  case PF_Cmd_GLOBAL_SETUP:
    err = GlobalSetup(in_data, out_data, params, output);
    break;

  case PF_Cmd_PARAMS_SETUP:
    err = ParamsSetup(in_data, out_data, params, output);
    break;

  case PF_Cmd_FRAME_SETUP:
    err = FrameSetup(in_data, out_data, params, output);
    break;

  case PF_Cmd_FRAME_SETDOWN:
    // CRITICAL FIX #3: Add missing PF_Cmd_FRAME_SETDOWN handler
    // Paired with FRAME_SETUP, called after rendering completes
    err = PF_Err_NONE;
    break;

  case PF_Cmd_RENDER:
    err = Render(in_data, out_data, params, output);
    break;

  case PF_Cmd_EVENT:
    // Called for UI events (e.g., parameter changes)
    err = PF_Err_NONE;
    break;

  case PF_Cmd_GET_FLATTENED_SEQUENCE_DATA:
    // Called to get flattened sequence data for project saving
    err = PF_Err_NONE;
    break;

  case PF_Cmd_COMPLETELY_GENERAL:
    // Called for completely general effect calls via AEGP (SDK 25.6 uses COMPLETELY_GENERAL, not COMPLETE_GENERAL)
    err = PF_Err_NONE;
    break;

  default:
    // Unhandled commands (e.g. PF_Cmd_SEQUENCE_SETUP, which AE always sends)
    // must succeed; only Render/ParamsSetup report real errors. Matches the
    // sibling products' dispatch convention.
    break;
  }

  return err;
}
