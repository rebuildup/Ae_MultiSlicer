// ---------------------------------------------------------------------------
// VERBATIM EXTRACT from MultiSlicer.cpp @ c5bf994b6de6f562564037aed00902ef50e51fd7
// (lines 41-48 and 202-643 of the baseline blob; see ref/extract_kernel.sh).
// Do not edit. Regenerate with: ref/extract_kernel.sh
// ---------------------------------------------------------------------------
// Clamp helper for color values
template <typename T> static inline T CLAMP(T value, T min, T max) {
  if (value < min)
    return min;
  if (value > max)
    return max;
  return value;
}
static float GetRandomValue(A_long seed, A_long index) {
  // Multiplicative hash using prime numbers for good distribution
  A_long hash = ((seed * RANDOM_HASH_MULT1) + (index * RANDOM_HASH_MULT2)) & RANDOM_HASH_MASK;
  float result = (float)hash / (float)RANDOM_HASH_MASK;

  // Apply sine-based transformation for more appealing randomness
  // Constants chosen to avoid periodic patterns
  result = fabsf(sinf(result * RANDOM_SINE_MULT) * RANDOM_SINE_ADD);
  result = result - floorf(result);

  return result;
}

// Nearest neighbor sampling to preserve source colors without interpolation
static PF_Pixel SampleSourcePixel8(float srcX, float srcY,
                                   const SliceContext *ctx) {
  PF_Pixel result = {0, 0, 0, 0};

  // Round to nearest integer
  A_long x = static_cast<A_long>(srcX + SAMPLE_ROUND_OFFSET);
  A_long y = static_cast<A_long>(srcY + SAMPLE_ROUND_OFFSET);

  if (x < 0 || x >= ctx->width || y < 0 || y >= ctx->height) {
    return result;
  }

  PF_Pixel *p = reinterpret_cast<PF_Pixel *>(
      reinterpret_cast<char *>(ctx->srcData) + y * ctx->rowbytes +
      x * static_cast<A_long>(sizeof(PF_Pixel)));

  return *p;
}

// Nearest neighbor sampling to preserve source colors without interpolation (16-bit)
static PF_Pixel16 SampleSourcePixel16(float srcX, float srcY,
                                      const SliceContext *ctx) {
  PF_Pixel16 result = {0, 0, 0, 0};

  // Round to nearest integer
  A_long x = static_cast<A_long>(srcX + SAMPLE_ROUND_OFFSET);
  A_long y = static_cast<A_long>(srcY + SAMPLE_ROUND_OFFSET);

  if (x < 0 || x >= ctx->width || y < 0 || y >= ctx->height) {
    return result;
  }

  PF_Pixel16 *p = reinterpret_cast<PF_Pixel16 *>(
      reinterpret_cast<char *>(ctx->srcData) + y * ctx->rowbytes +
      x * static_cast<A_long>(sizeof(PF_Pixel16)));

  return *p;
}

static inline void ComputeShiftedSourceCoords(const SliceContext *ctx,
                                              const SliceSegment &segment,
                                              float worldX, float worldY,
                                              float &srcX, float &srcY) {
  float offsetPixels =
      ctx->shiftAmount * segment.shiftRandomFactor * segment.shiftDirection;
  srcX = worldX + ctx->shiftDirX * offsetPixels;
  srcY = worldY + ctx->shiftDirY * offsetPixels;
}

/**
 * Rotate a 2D point around a center point.
 *
 * Performs counter-clockwise rotation using pre-computed cosine/sine values
 * for efficiency. The rotation formula:
 *   newX = centerX + (x - centerX) * cos(angle) - (y - centerY) * sin(angle)
 *   newY = centerY + (x - centerX) * sin(angle) + (y - centerY) * cos(angle)
 *
 * @param centerX X coordinate of rotation center point
 * @param centerY Y coordinate of rotation center point
 * @param x In/out parameter: X coordinate to rotate (modified in place)
 * @param y In/out parameter: Y coordinate to rotate (modified in place)
 * @param angleCos Pre-computed cosine of the rotation angle
 * @param angleSin Pre-computed sine of the rotation angle
 */
static void RotatePoint(float centerX, float centerY, float &x, float &y,
                        float angleCos, float angleSin) {
  float dx = x - centerX;
  float dy = y - centerY;

  // Rotate the point using standard 2D rotation matrix
  float newX = dx * angleCos - dy * angleSin + centerX;
  float newY = dx * angleSin + dy * angleCos + centerY;

  x = newX;
  y = newY;
}

/**
 * Binary search to find the slice containing a given slice-space coordinate.
 *
 * Searches for the slice whose [sliceStart, sliceEnd] range contains the
 * given coordinate. Uses linear search for small slice counts (<=8) for
 * better cache locality, and binary search for larger counts.
 *
 * Return value behavior:
 * - Returns first slice (index 0) if coordinate is before the first slice
 * - Returns last slice (numSlices-1) if coordinate is after the last slice
 * - Returns -1 only if numSlices <= 0 (invalid/empty state)
 *
 * @param ctx Slice context containing segment array and slice count
 * @param sliceX Coordinate in slice space to find containing slice for
 * @return Index of the containing slice, -1 if numSlices <= 0
 */
static inline A_long FindSliceIndex(const SliceContext *ctx, float sliceX) {
  const A_long numSlices = ctx->numSlices;

  if (numSlices <= 0) {
    return -1;
  }

  // Fast path: single slice
  if (numSlices == 1) {
    return 0;
  }

  const SliceSegment *segments = ctx->segments;

  // Check if before first slice - return first slice
  if (sliceX < segments[0].sliceStart) {
    return 0;
  }

  // Check if after last slice - return last slice
  if (sliceX > segments[numSlices - 1].sliceEnd) {
    return numSlices - 1;
  }

  // For small slice counts, linear search is faster due to cache locality
  if (numSlices <= BINARY_SEARCH_THRESHOLD) {
    for (A_long i = 0; i < numSlices; ++i) {
      if (sliceX >= segments[i].sliceStart && sliceX <= segments[i].sliceEnd) {
        return i;
      }
    }
    // Fallback to nearest
    return 0;
  }

  // Binary search for larger slice counts
  A_long low = 0;
  A_long high = numSlices - 1;

  while (low <= high) {
    A_long mid = (low + high) >> 1;
    const SliceSegment &seg = segments[mid];

    if (sliceX < seg.sliceStart) {
      high = mid - 1;
    } else if (sliceX > seg.sliceEnd) {
      low = mid + 1;
    } else {
      return mid;
    }
  }

  // Should not reach here, but return nearest slice
  return (low < numSlices) ? low : numSlices - 1;
}

// =============================================================================
// Template-based pixel processing for both 8-bit and 16-bit color depths
// =============================================================================

/**
 * Template function to process a single pixel for slice effects.
 *
 * This function implements the core slice rendering logic:
 * 1. Converts buffer coordinates to layer coordinates
 * 2. Rotates the point by the slice angle around the anchor point
 * 3. Finds the appropriate slice using optimized binary/linear search
 * 4. Accumulates pixel data from the slice and its neighbors for soft edge blending
 * 5. Outputs RGB from the slice with highest coverage, accumulated alpha
 *
 * Template parameters:
 * - PixelType: PF_Pixel for 8-bit, PF_Pixel16 for 16-bit
 * - ChannelType: A_u_char for 8-bit, A_u_short for 16-bit
 * - MaxChannel: 255 for 8-bit, PF_MAX_CHAN16 for 16-bit
 * - SampleFunc: SampleSourcePixel8 or SampleSourcePixel16
 *
 * @param refcon Pointer to SliceContext containing rendering parameters
 * @param x X coordinate in buffer space
 * @param y Y coordinate in buffer space
 * @param in Input pixel (unused, kept for iterate signature compatibility)
 * @param out Output pixel to write result
 * @return PF_Err error code (always PF_Err_NONE)
 */
template <typename PixelType, typename ChannelType, ChannelType MaxChannel,
          PixelType (*SampleFunc)(float, float, const SliceContext *)>
static PF_Err ProcessMultiSliceT(void *refcon, A_long x, A_long y,
                                  PixelType *in, PixelType *out) {
  (void)in; // Unused - kept for iterate callback signature
  PF_Err err = PF_Err_NONE;
  const SliceContext *ctx = reinterpret_cast<const SliceContext *>(refcon);

  if (!ctx || ctx->numSlices <= 0) {
    out->alpha = out->red = out->green = out->blue = 0;
    return err;
  }

  // Convert buffer coordinates to layer coordinates
  // Buffer coord (x,y) -> Layer coord (x - origin_x, y - origin_y)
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

  // Accumulate contributions from adjacent slices for soft edge blending
  // Alpha: Additive blending (sum of coverages)
  // RGB: Select color from slice with highest coverage
  // CRITICAL FIX: Ignore transparent (alpha=0) pixels when selecting RGB,
  // to prevent picking "black" from outside the slice boundary
  float accumA = 0.0f;
  PixelType bestPixel = {0, 0, 0, 0};
  float maxCoverage = -1.0f;

  // Lambda to accumulate contribution from a single slice
  auto accumulateSlice = [&](A_long sliceIdx) {
    if (sliceIdx < 0 || sliceIdx >= ctx->numSlices)
      return;

    const SliceSegment &seg = ctx->segments[sliceIdx];

    // Calculate soft coverage based on distance from visible slice edges
    float coverage = 1.0f;
    constexpr float feather = DEFAULT_FEATHER;

    if (sliceX < seg.visibleStart - feather ||
        sliceX > seg.visibleEnd + feather) {
      return; // Outside feathered region
    } else if (sliceX < seg.visibleStart + feather) {
      // Fade in at leading edge
      coverage = (sliceX - (seg.visibleStart - feather)) / FEATHER_SOFT_EDGE;
    } else if (sliceX > seg.visibleEnd - feather) {
      // Fade out at trailing edge
      coverage = ((seg.visibleEnd + feather) - sliceX) / FEATHER_SOFT_EDGE;
    }

    if (coverage <= COVERAGE_THRESHOLD)
      return;

    // Compute source coordinates with shift applied
    float srcX = 0.0f, srcY = 0.0f;
    ComputeShiftedSourceCoords(ctx, seg, worldX, worldY, srcX, srcY);
    PixelType p = SampleFunc(srcX, srcY, ctx);

    // Accumulate Alpha
    accumA += static_cast<float>(p.alpha) * coverage;

    // Logic to select best RGB:
    // Prioritize opaque pixels over transparent ones.
    // If both opaque (or both transparent), pick highest coverage.
    bool currentIsOpaque = (p.alpha > 0);
    bool bestIsOpaque = (bestPixel.alpha > 0);

    if (currentIsOpaque && !bestIsOpaque) {
      // Found an opaque pixel, take it immediately
      maxCoverage = coverage;
      bestPixel = p;
    } else if (currentIsOpaque == bestIsOpaque) {
      // Both opaque or both transparent -> use coverage
      if (coverage > maxCoverage) {
        maxCoverage = coverage;
        bestPixel = p;
      }
    }
  };

  // Accumulate from primary slice and adjacent slices for edge blending
  accumulateSlice(idx);
  accumulateSlice(idx - 1);
  accumulateSlice(idx + 1);

  // Output: RGB from the best pixel (untouched), Alpha accumulated
  const float maxC = static_cast<float>(MaxChannel);
  out->alpha = static_cast<ChannelType>(CLAMP(accumA + 0.5f, 0.0f, maxC));
  out->red = bestPixel.red;
  out->green = bestPixel.green;
  out->blue = bestPixel.blue;

  return err;
}

// =============================================================================
// Iterate callback wrappers for template functions
// CRITICAL FIX #1: Replace std::thread with SDK Iterate Pattern
// =============================================================================

static PF_Err Iterate8Callback(void *refcon, A_long x, A_long y, PF_Pixel *in, PF_Pixel *out) {
  return ProcessMultiSliceT<PF_Pixel, A_u_char, 255, SampleSourcePixel8>(refcon, x, y, in, out);
}

static PF_Err Iterate16Callback(void *refcon, A_long x, A_long y, PF_Pixel16 *in, PF_Pixel16 *out) {
  return ProcessMultiSliceT<PF_Pixel16, A_u_short, PF_MAX_CHAN16, SampleSourcePixel16>(refcon, x, y, in, out);
}

// =============================================================================
// Division points calculation - extracted from Render for modularity
// =============================================================================

/**
 * Calculate division points that define slice boundaries.
 *
 * Creates randomized but ordered division points across the slice length:
 * 1. Sets first and last points at slice boundaries
 * 2. Distributes remaining points with average spacing
 * 3. Applies random offsets for visual variety (70% get 20-90% spacing, 30% get 100-180%)
 * 4. Sorts using insertion sort (optimal for small arrays)
 * 5. Enforces minimum spacing (5% of average) to prevent overlap
 * 6. Scales to fit full range if needed (prevents compression at edges)
 *
 * @param seed Random seed for consistent patterns
 * @param numSlices Number of slices to create
 * @param sliceLength Total length of slice space
 * @param divPoints Output array of size (numSlices + 1) for division points
 */
static void CalculateDivisionPoints(A_long seed, A_long numSlices, float sliceLength, float *divPoints) {
  // Set first and last division points at slice boundaries
  divPoints[0] = -sliceLength / 2.0f;
  divPoints[numSlices] = sliceLength / 2.0f;

  // Calculate baseline random offset for organic feel
  float baselineOffset = (GetRandomValue(seed, SEARCH_HASH_BASE1) - RANDOM_ROUND_THRESHOLD) * sliceLength * SEARCH_LENGTH_MARGIN;
  float avgSpacing = sliceLength / numSlices;

  if (numSlices > 1) {
    // Initial even distribution
    for (A_long i = 1; i < numSlices; i++) {
      divPoints[i] = divPoints[0] + (i * avgSpacing);
    }

    // Apply random offsets for visual variety
    // Distribution: 70% get 20-90% spacing, 30% get 100-180% spacing
    for (A_long i = 1; i < numSlices; i++) {
      float baseRandom = GetRandomValue(seed, i * DIV_BASE_RANDOM_INDEX1 + DIV_BASE_RANDOM_INDEX2);
      float randomFactor;
      if (baseRandom < DIV_RANDOM_THRESHOLD_1) {
        randomFactor = DIV_RANDOM_FACTOR_LOW + (baseRandom / DIV_RANDOM_THRESHOLD_1) * DIV_RANDOM_THRESHOLD_1;
      } else {
        randomFactor = DIV_RANDOM_FACTOR_HIGH + ((baseRandom - DIV_RANDOM_THRESHOLD_1) / DIV_RANDOM_THRESHOLD_2) * DIV_RANDOM_FACTOR_MAX;
      }

      float offset = (randomFactor - DIV_RANDOM_FACTOR_HIGH) * avgSpacing;
      divPoints[i] += offset + baselineOffset;
    }

    // Sort division points (insertion sort - small array, good cache locality)
    for (A_long i = 1; i < numSlices; i++) {
      float key = divPoints[i];
      A_long j = i - 1;
      while (j >= 0 && divPoints[j] > key) {
        divPoints[j + 1] = divPoints[j];
        j--;
      }
      divPoints[j + 1] = key;
    }

    // Enforce minimum spacing to prevent overlapping slices
    float minSpacing = avgSpacing * DIV_MIN_SPACING_RATIO;
    for (A_long i = 1; i < numSlices; i++) {
      if (divPoints[i] < divPoints[i - 1] + minSpacing) {
        divPoints[i] = divPoints[i - 1] + minSpacing;
      }
    }

    // Scale to fit full range if needed (prevents compression at edges)
    if (divPoints[numSlices - 1] < divPoints[numSlices] - minSpacing) {
      float actualRange = divPoints[numSlices - 1] - divPoints[0];
      float targetRange = divPoints[numSlices] - divPoints[0];

      if (actualRange > DIV_RANGE_CHECK_THRESHOLD) {
        // Proportional scaling
        for (A_long i = 1; i < numSlices; i++) {
          float relativePos = (divPoints[i] - divPoints[0]) / actualRange;
          divPoints[i] = divPoints[0] + relativePos * targetRange;
        }
      } else {
        // Fallback to even distribution
        for (A_long i = 1; i < numSlices; i++) {
          divPoints[i] = divPoints[0] + (i * targetRange / numSlices);
        }
      }
    }
  }
}

/**
 * Initialize slice segment metadata from division points.
 *
 * For each slice, calculates:
 * - Boundaries (sliceStart, sliceEnd) from division points
 * - Visible region (visibleStart, visibleEnd) based on width parameter
 *   (controls how much of each slice is displayed)
 * - Random shift direction (perpendicular to slice direction)
 * - Random shift magnitude (affects how far slices move)
 *
 * @param seed Random seed for consistent patterns
 * @param numSlices Number of slices to initialize
 * @param width Width parameter (0.0-1.0) for visible portion
 * @param shiftDirection Global shift direction (1.0 or -1.0)
 * @param divPoints Array of division points (size numSlices + 1)
 * @param segments Output array of SliceSegment structures (size numSlices)
 */
static void InitializeSliceSegments(A_long seed, A_long numSlices, float width,
                                     float shiftDirection, const float *divPoints,
                                     SliceSegment *segments) {
  for (A_long i = 0; i < numSlices; i++) {
    SliceSegment &segment = segments[i];

    // Set slice boundaries from division points
    segment.sliceStart = divPoints[i];
    segment.sliceEnd = divPoints[i + 1];
    float sliceWidth = segment.sliceEnd - segment.sliceStart;
    float sliceCenter = segment.sliceStart + (sliceWidth * 0.5f);

    // Calculate visible region based on width parameter
    float halfVisible = MAX(0.0f, sliceWidth * width * 0.5f);
    segment.visibleStart = sliceCenter - halfVisible;
    segment.visibleEnd = sliceCenter + halfVisible;

    // Generate random shift properties
    A_long dirSeed = (seed * DIR_SEED_MULT + i * DIR_SEED_OFFSET) & 0x7FFF;
    A_long factorSeed = (seed * FACTOR_SEED_MULT + i * FACTOR_SEED_OFFSET) & 0x7FFF;
    float randomDir = (GetRandomValue(dirSeed, 0) > 0.5f) ? 1.0f : -1.0f;
    float randomShiftFactor = DEFAULT_FEATHER + GetRandomValue(factorSeed, 0) * MAX_RANDOM_SHIFT_FACTOR;

    segment.shiftDirection = shiftDirection * randomDir;
    segment.shiftRandomFactor = randomShiftFactor;
  }
}

