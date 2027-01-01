#pragma once

#ifndef MULTISLICER_H
#define MULTISLICER_H

#define PF_DEEP_COLOR_AWARE 1

#include "AEConfig.h"

#ifdef AE_OS_WIN
typedef unsigned short PixelType;
#include <Windows.h>
#endif

#include "AE_Effect.h"
#include "AE_EffectCB.h"
#include "AE_EffectCBSuites.h"
#include "AE_GeneralPlug.h"
#include "AE_Macros.h"
#include "Param_Utils.h"
#include "String_Utils.h"
#include "entry.h"

/* Define PF_TABLE_BITS before including AEFX_ChannelDepthTpl.h */
#define PF_TABLE_BITS 12
#define PF_TABLE_SZ_16 4096

#include "AEFX_ChannelDepthTpl.h"
#include "AEGP_SuiteHandler.h"
#include <algorithm>

#include "MultiSlicer_Strings.h"

/* Versioning information */
#define MAJOR_VERSION 1
#define MINOR_VERSION 1
#define BUG_VERSION 0
#define STAGE_VERSION PF_Stage_DEVELOP
#define BUILD_VERSION 1

#define MULTISLICER_WIDTH_MIN 0
#define MULTISLICER_WIDTH_MAX 100
#define MULTISLICER_WIDTH_DFLT 100

#define MULTISLICER_SLICES_MIN 2
#define MULTISLICER_SLICES_MAX 100
#define MULTISLICER_SLICES_DFLT 10

#define MULTISLICER_SEED_MIN 0
#define MULTISLICER_SEED_MAX 10000
#define MULTISLICER_SEED_DFLT 1234

#define MULTISLICER_ANGLE_DFLT 0
#define MULTISLICER_ANCHOR_X_DFLT 50
#define MULTISLICER_ANCHOR_Y_DFLT 50

// Expansion calculation constants
#define EXPANSION_MULTIPLIER 2.5f
#define EXPANSION_MARGIN 5
#define MAX_EXPANSION 25000

// Edge/no-op thresholds (host-side early exit + FrameSetup)
#define FULL_WIDTH_THRESHOLD 1.0f
#define WIDTH_TOLERANCE 0.0001f
#define NO_EFFECT_THRESHOLD 0.001f

// Sampling and coordinate constants
// The RNG, division-point, segment and sampling constants now live in the
// Rust render core (core/render-core/src/lib.rs); the verbatim legacy
// values are preserved in ref/ae_stub/kernel_defs.inc for the reference
// harness. FIXED_POINT_SCALE stays here: the host does the anchor
// fixed-point conversion (docs/spec/render-core-contract.md S6.1).
#define FIXED_POINT_SCALE 65536.0f

enum {
  MULTISLICER_INPUT = 0,
  MULTISLICER_SHIFT,
  MULTISLICER_WIDTH,
  MULTISLICER_SLICES,
  MULTISLICER_ANCHOR_POINT,
  MULTISLICER_ANGLE,
  MULTISLICER_SEED,
  MULTISLICER_NUM_PARAMS
};

enum {
  SHIFT_DISK_ID = 1,
  WIDTH_DISK_ID,
  SLICES_DISK_ID,
  ANCHOR_POINT_DISK_ID,
  ANGLE_DISK_ID,
  SEED_DISK_ID
};

// The slice segment/context types moved to the Rust render core together
// with the pixel kernel (docs/spec/render-core-contract.md). The host talks
// to the core through AcParams/AcBuffer (core/render-ffi/include/
// multislicer_render.h).

extern "C" {
DllExport PF_Err EffectMain(PF_Cmd cmd, PF_InData *in_data,
                            PF_OutData *out_data, PF_ParamDef *params[],
                            PF_LayerDef *output, void *extra);

DllExport PF_Err PluginDataEntryFunction2(
    PF_PluginDataPtr inPtr, PF_PluginDataCB2 inPluginDataCallBackPtr,
    SPBasicSuite *inSPBasicSuitePtr, const char *inHostName,
    const char *inHostVersion);
}

#endif // MULTISLICER_H
