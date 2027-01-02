//! Slice lookup (legacy `FindSliceIndex`, bit-exact).
//!
//! Return behavior (contract §6.5): the first slice before the table, the
//! last slice after it, `-1` only when the table is empty.

use crate::segments::SegmentRow;
use crate::BINARY_SEARCH_THRESHOLD;

pub fn find_slice_index(segments: &[SegmentRow], slice_x: f32) -> i64 {
    let num_slices = segments.len() as i64;

    if num_slices <= 0 {
        return -1;
    }
    if num_slices == 1 {
        return 0;
    }

    // before the first slice -> first slice
    if slice_x < segments[0].slice_start {
        return 0;
    }
    // after the last slice -> last slice
    if slice_x > segments[(num_slices - 1) as usize].slice_end {
        return num_slices - 1;
    }

    // small tables: linear scan (cache locality, like the legacy code)
    if num_slices <= BINARY_SEARCH_THRESHOLD as i64 {
        for (i, seg) in segments.iter().enumerate() {
            if slice_x >= seg.slice_start && slice_x <= seg.slice_end {
                return i as i64;
            }
        }
        // fallback to nearest (unreachable when the table is consistent)
        return 0;
    }

    // binary search for larger tables
    let mut low: i64 = 0;
    let mut high: i64 = num_slices - 1;

    while low <= high {
        let mid = (low + high) >> 1;
        let seg = &segments[mid as usize];

        if slice_x < seg.slice_start {
            high = mid - 1;
        } else if slice_x > seg.slice_end {
            low = mid + 1;
        } else {
            return mid;
        }
    }

    if low < num_slices {
        low
    } else {
        num_slices - 1
    }
}
