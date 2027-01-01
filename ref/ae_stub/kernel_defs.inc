// ---------------------------------------------------------------------------
// VERBATIM EXTRACT from MultiSlicer.h @ c5bf994b6de6f562564037aed00902ef50e51fd7
// (lines 57-155 of the baseline blob; see ref/extract_kernel.sh).
// Do not edit. Regenerate with: ref/extract_kernel.sh
// ---------------------------------------------------------------------------
// Expansion calculation constants
#define EXPANSION_MULTIPLIER 2.5f
#define EXPANSION_MARGIN 5
#define MAX_EXPANSION 25000

// Feather and edge constants
#define DEFAULT_FEATHER 0.5f
#define FULL_WIDTH_THRESHOLD 1.0f
#define WIDTH_TOLERANCE 0.0001f
#define NO_EFFECT_THRESHOLD 0.001f

// Random seed multipliers
#define DIR_SEED_MULT 17
#define DIR_SEED_OFFSET 31
#define FACTOR_SEED_MULT 23
#define FACTOR_SEED_OFFSET 41
#define MAX_RANDOM_SHIFT_FACTOR 1.5f

// GetRandomValue algorithm constants (Tiny Mersenne Twister variant)
#define RANDOM_HASH_MULT1 1099087
#define RANDOM_HASH_MULT2 2654435761
#define RANDOM_HASH_MASK 0x7FFFFFFF
#define RANDOM_SINE_MULT 12.9898f
#define RANDOM_SINE_ADD 43758.5453f
#define RANDOM_ROUND_THRESHOLD 0.5f

// Division point calculation constants
#define DIV_BASE_RANDOM_INDEX1 3779
#define DIV_BASE_RANDOM_INDEX2 2971
#define DIV_RANDOM_THRESHOLD_1 0.7f
#define DIV_RANDOM_THRESHOLD_2 0.3f
#define DIV_RANDOM_FACTOR_LOW 0.2f
#define DIV_RANDOM_FACTOR_HIGH 1.0f
#define DIV_RANDOM_FACTOR_MAX 0.8f
#define DIV_MIN_SPACING_RATIO 0.05f
#define DIV_RANGE_CHECK_THRESHOLD 0.001f

// Sampling and coordinate constants
#define SAMPLE_ROUND_OFFSET 0.5f
#define BINARY_SEARCH_THRESHOLD 8
#define COVERAGE_THRESHOLD 0.001f
#define FEATHER_SOFT_EDGE (2.0f * DEFAULT_FEATHER)
#define FIXED_POINT_SCALE 65536.0f

// Search algorithm constants
#define SEARCH_HASH_BASE1 12345
#define SEARCH_LENGTH_MARGIN 0.1f
#define SEARCH_SLICE_VARIETY 2.0f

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

// Slice metadata describing each horizontal band in slice space
typedef struct {
  float sliceStart;
  float sliceEnd;
  float visibleStart;
  float visibleEnd;
  float shiftDirection;
  float shiftRandomFactor;
} SliceSegment;

// Context shared across iterate callbacks
typedef struct {
  void *srcData;
  A_long rowbytes;
  A_long width;
  A_long height;
  float centerX;
  float centerY;
  float angleCos;
  float angleSin;
  float shiftDirX;
  float shiftDirY;
  float shiftAmount;
  A_long numSlices;
  const SliceSegment *segments;
  float pixelSpan;
  // Origin offset for coordinate transformation (buffer coords -> layer coords)
  float output_origin_x;
  float output_origin_y;
} SliceContext;
