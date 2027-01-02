//! Buffer views with explicit geometry and row stride.
//!
//! Pixel memory layout equals the AE SDK PF_Pixel / PF_Pixel16 /
//! PF_PixelFloat struct field order (alpha, red, green, blue) — byte 0 of a
//! pixel is alpha (contract §3; as a little-endian u32 this reads 0xBBGGRRAA).
//! Row padding (bytes between `width * pixel_size` and `row_bytes`) is never
//! read from the input and never written to the output.

use crate::Depth;

/// Non-owning input buffer specification.
#[derive(Clone, Copy, Debug)]
pub struct InBuffer<'a> {
    pub data: &'a [u8],
    pub width: u32,
    pub height: u32,
    pub row_bytes: usize,
    pub depth: Depth,
}

/// Mutable output buffer specification.
#[derive(Debug)]
pub struct OutBuffer<'a> {
    pub data: &'a mut [u8],
    pub width: u32,
    pub height: u32,
    pub row_bytes: usize,
    pub depth: Depth,
}

impl Depth {
    pub fn pixel_size(self) -> usize {
        match self {
            Depth::B8 => 4,
            Depth::B16 => 8,
            Depth::B32 => 16,
        }
    }

    /// Host-side mapping (`PF_WORLD_IS_DEEP`): 16bpc world → 16, else 8.
    /// 32 exists only for the FFI common ABI / tests (contract §3).
    pub fn from_code(code: u8) -> Option<Depth> {
        match code {
            8 => Some(Depth::B8),
            16 => Some(Depth::B16),
            32 => Some(Depth::B32),
            _ => None,
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Depth::B8 => 8,
            Depth::B16 => 16,
            Depth::B32 => 32,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BufferError {
    /// `data.len() != row_bytes * height`
    LengthMismatch,
    /// `row_bytes < width * pixel_size`
    RowTooSmall,
    /// width or height is zero
    EmptyGeometry,
}

fn check_geometry(
    data_len: usize,
    width: u32,
    height: u32,
    row_bytes: usize,
    depth: Depth,
) -> Result<(), BufferError> {
    if width == 0 || height == 0 {
        return Err(BufferError::EmptyGeometry);
    }
    let min_row = (width as usize)
        .checked_mul(depth.pixel_size())
        .ok_or(BufferError::RowTooSmall)?;
    if row_bytes < min_row {
        return Err(BufferError::RowTooSmall);
    }
    // The caller-provided slice must cover exactly row_bytes * height bytes;
    // an overflow here means the geometry cannot describe the allocation.
    let total = (row_bytes as u64)
        .checked_mul(height as u64)
        .filter(|t| *t <= usize::MAX as u64)
        .ok_or(BufferError::LengthMismatch)? as usize;
    if data_len != total {
        return Err(BufferError::LengthMismatch);
    }
    Ok(())
}

impl<'a> InBuffer<'a> {
    pub fn new(
        data: &'a [u8],
        width: u32,
        height: u32,
        row_bytes: usize,
        depth: Depth,
    ) -> Result<Self, BufferError> {
        check_geometry(data.len(), width, height, row_bytes, depth)?;
        Ok(InBuffer {
            data,
            width,
            height,
            row_bytes,
            depth,
        })
    }
}

impl<'a> OutBuffer<'a> {
    pub fn new(
        data: &'a mut [u8],
        width: u32,
        height: u32,
        row_bytes: usize,
        depth: Depth,
    ) -> Result<Self, BufferError> {
        check_geometry(data.len(), width, height, row_bytes, depth)?;
        Ok(OutBuffer {
            data,
            width,
            height,
            row_bytes,
            depth,
        })
    }
}
