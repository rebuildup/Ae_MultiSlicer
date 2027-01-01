//! Comparison case matrix for the aexlo driver.
//!
//! The parameter values mirror the golden cases (ref/harness.cpp kCases →
//! verify/golden/manifest.json) so the host-external comparison covers the
//! same conditions: fixed/different seed, min/many slices, rotation,
//! negative shift, partial width, transparency, and both host depths.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Depth {
    B8,
    B16,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Case {
    pub name: &'static str,
    pub depth: Depth,
    pub width: u32,
    pub height: u32,
    /// Shift (raw parameter value)
    pub shift: f32,
    /// Width (raw parameter value, 0..100)
    pub width_raw: f32,
    pub slices: i32,
    pub anchor_x: f32,
    pub anchor_y: f32,
    pub angle_deg: f32,
    pub seed: i32,
}

pub const CASES: &[Case] = &[
    Case { name: "d8_default", depth: Depth::B8, width: 33, height: 21, shift: 12.0, width_raw: 100.0, slices: 10, anchor_x: 50.0, anchor_y: 50.0, angle_deg: 0.0, seed: 0 },
    Case { name: "d16_default", depth: Depth::B16, width: 33, height: 21, shift: 12.0, width_raw: 100.0, slices: 10, anchor_x: 50.0, anchor_y: 50.0, angle_deg: 0.0, seed: 0 },
    Case { name: "d8_seed_alt", depth: Depth::B8, width: 33, height: 21, shift: -15.0, width_raw: 100.0, slices: 25, anchor_x: 16.0, anchor_y: 10.0, angle_deg: 5.0, seed: 1234 },
    Case { name: "d8_min_slices", depth: Depth::B8, width: 33, height: 21, shift: 9.0, width_raw: 100.0, slices: 2, anchor_x: 16.0, anchor_y: 10.0, angle_deg: 15.0, seed: 77 },
    Case { name: "d8_many_slices", depth: Depth::B8, width: 33, height: 21, shift: 20.0, width_raw: 100.0, slices: 500, anchor_x: 16.5, anchor_y: 10.5, angle_deg: -30.0, seed: 42 },
    Case { name: "d8_rot90", depth: Depth::B8, width: 33, height: 21, shift: 8.0, width_raw: 100.0, slices: 16, anchor_x: 16.0, anchor_y: 10.0, angle_deg: 90.0, seed: 5 },
    Case { name: "d8_partial_width", depth: Depth::B8, width: 33, height: 21, shift: 0.0, width_raw: 40.0, slices: 7, anchor_x: 16.0, anchor_y: 10.0, angle_deg: 0.0, seed: 3 },
    Case { name: "d8_transparent", depth: Depth::B8, width: 33, height: 21, shift: 25.0, width_raw: 80.0, slices: 8, anchor_x: 16.0, anchor_y: 10.0, angle_deg: 10.0, seed: 88 },
    Case { name: "d16_small_shift", depth: Depth::B16, width: 33, height: 21, shift: 0.5, width_raw: 100.0, slices: 100, anchor_x: 16.0, anchor_y: 10.0, angle_deg: 45.0, seed: 11 },
    Case { name: "d16_seeded", depth: Depth::B16, width: 33, height: 21, shift: -17.0, width_raw: 60.0, slices: 64, anchor_x: 16.0, anchor_y: 10.0, angle_deg: 33.0, seed: 999 },
];

impl Case {
    /// Input layer content: deterministic pattern including transparent rows
    /// and hard vertical edges (same generator family as ref/harness.cpp).
    /// Returns RGBA byte order (aexlo `Pixel::from_rgba`).
    pub fn input_pixel(&self, x: u32, y: u32, state: &mut u32) -> [u8; 4] {
        *state = state
            .wrapping_mul(1664525)
            .wrapping_add(1013904223);
        let v = *state;
        let mut r = (v & 0xFF) as u8;
        let mut g = ((v >> 8) & 0xFF) as u8;
        let mut b = ((v >> 16) & 0xFF) as u8;
        let mut a = ((v >> 24) & 0xFF) as u8;
        if ((x ^ y) & 1) == 0 {
            std::mem::swap(&mut r, &mut b);
        }
        if y % 5 == 2 {
            a = 0;
        } else if y % 5 == 4 {
            a >>= 2;
        }
        if x % 16 < 8 {
            r ^= 0xC0;
            g ^= 0xC0;
            b ^= 0xC0;
        }
        [r, g, b, a] // RGBA order for aexlo Pixel::from_rgba
    }
}
