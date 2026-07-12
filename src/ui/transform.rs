//! Rotate portrait frames for landscape mountings (portrait X map is in `pixels::panel_x`).

use crate::drivers::frame::{FRAME_BYTES, FRAME_HEIGHT, FRAME_WIDTH};
use crate::drivers::ili9225::rotation::Rotation;

/// Re-orient `src` (176×220 portrait) into `scratch` for the panel. Returns the slice to blit.
pub fn transform_for_blit<'a>(
    src: &'a [u8],
    rotation: Rotation,
    scratch: &'a mut [u8; FRAME_BYTES],
) -> &'a [u8] {
    match rotation {
        Rotation::Portrait | Rotation::Portrait180 => src,
        Rotation::Landscape => {
            rotate_90_cw(src, scratch);
            scratch
        }
        Rotation::Landscape180 => {
            rotate_90_ccw(src, scratch);
            scratch
        }
    }
}

/// 90° clockwise: 176×220 → 220×176.
fn rotate_90_cw(src: &[u8], dst: &mut [u8]) {
    let sw = FRAME_WIDTH;
    let sh = FRAME_HEIGHT;
    for sy in 0..sh {
        for sx in 0..sw {
            let dx = sh - 1 - sy;
            let dy = sx;
            copy_pixel(src, dst, sy * sw + sx, dy * sh + dx);
        }
    }
}

/// 90° counter-clockwise: 176×220 → 220×176.
fn rotate_90_ccw(src: &[u8], dst: &mut [u8]) {
    let sw = FRAME_WIDTH;
    let sh = FRAME_HEIGHT;
    for sy in 0..sh {
        for sx in 0..sw {
            let dx = sy;
            let dy = sw - 1 - sx;
            copy_pixel(src, dst, sy * sw + sx, dy * sh + dx);
        }
    }
}

#[inline]
fn copy_pixel(src: &[u8], dst: &mut [u8], src_px: usize, dst_px: usize) {
    let si = src_px * 2;
    let di = dst_px * 2;
    dst[di] = src[si];
    dst[di + 1] = src[si + 1];
}
