//! Division points (legacy `CalculateDivisionPoints`, bit-exact).
//!
//! Builds the (num_slices + 1) division-point table once per frame; the
//! table is then reused by every pixel of the frame (contract §6.3).

use crate::rng::get_random_value;
use crate::{
    DIV_BASE_RANDOM_INDEX1, DIV_BASE_RANDOM_INDEX2, DIV_MIN_SPACING_RATIO, DIV_RANDOM_FACTOR_HIGH,
    DIV_RANDOM_FACTOR_LOW, DIV_RANDOM_FACTOR_MAX, DIV_RANDOM_THRESHOLD_1, DIV_RANDOM_THRESHOLD_2,
    DIV_RANGE_CHECK_THRESHOLD, RANDOM_ROUND_THRESHOLD, SEARCH_HASH_BASE1, SEARCH_LENGTH_MARGIN,
};

/// Writes `num_slices + 1` division points into `div_points`.
///
/// Mirrors the legacy function operation-for-operation, including the
/// insertion sort, minimum-spacing enforcement, and the final range scaling.
pub fn calculate_division_points(
    seed: i32,
    num_slices: i32,
    slice_length: f32,
    div_points: &mut [f32],
) {
    debug_assert_eq!(div_points.len(), num_slices as usize + 1);
    let n = num_slices;
    div_points[0] = -slice_length / 2.0;
    div_points[n as usize] = slice_length / 2.0;

    let baseline_offset = (get_random_value(seed, SEARCH_HASH_BASE1) - RANDOM_ROUND_THRESHOLD)
        * slice_length
        * SEARCH_LENGTH_MARGIN;
    let avg_spacing = slice_length / n as f32;

    if n > 1 {
        // initial even distribution
        for i in 1..n {
            div_points[i as usize] = div_points[0] + (i as f32) * avg_spacing;
        }

        // random offsets for visual variety
        for i in 1..n {
            let base_random =
                get_random_value(seed, i * DIV_BASE_RANDOM_INDEX1 + DIV_BASE_RANDOM_INDEX2);
            let random_factor = if base_random < DIV_RANDOM_THRESHOLD_1 {
                DIV_RANDOM_FACTOR_LOW
                    + (base_random / DIV_RANDOM_THRESHOLD_1) * DIV_RANDOM_THRESHOLD_1
            } else {
                DIV_RANDOM_FACTOR_HIGH
                    + ((base_random - DIV_RANDOM_THRESHOLD_1) / DIV_RANDOM_THRESHOLD_2)
                        * DIV_RANDOM_FACTOR_MAX
            };

            let offset = (random_factor - DIV_RANDOM_FACTOR_HIGH) * avg_spacing;
            div_points[i as usize] += offset + baseline_offset;
        }

        // insertion sort (small arrays)
        for i in 1..n {
            let key = div_points[i as usize];
            let mut j = i - 1;
            while j >= 0 && div_points[j as usize] > key {
                div_points[(j + 1) as usize] = div_points[j as usize];
                j -= 1;
            }
            div_points[(j + 1) as usize] = key;
        }

        // enforce minimum spacing
        let min_spacing = avg_spacing * DIV_MIN_SPACING_RATIO;
        for i in 1..n {
            if div_points[i as usize] < div_points[(i - 1) as usize] + min_spacing {
                div_points[i as usize] = div_points[(i - 1) as usize] + min_spacing;
            }
        }

        // scale to fit the full range if needed
        if div_points[(n - 1) as usize] < div_points[n as usize] - min_spacing {
            let actual_range = div_points[(n - 1) as usize] - div_points[0];
            let target_range = div_points[n as usize] - div_points[0];

            if actual_range > DIV_RANGE_CHECK_THRESHOLD {
                for i in 1..n {
                    let relative_pos = (div_points[i as usize] - div_points[0]) / actual_range;
                    div_points[i as usize] = div_points[0] + relative_pos * target_range;
                }
            } else {
                for i in 1..n {
                    div_points[i as usize] = div_points[0] + (i as f32) * target_range / n as f32;
                }
            }
        }
    }
}
