//! Full-frame brand assets (RGB565, 176×220).

use crate::drivers::frame::{FRAME_HEIGHT, FRAME_WIDTH};
use crate::drivers::ili9225::commands::rgb565;
use crate::ui::font::pixels;

/// Portrait logo with wordmark — `logos/Logo with text square.svg` (bg stripped).
pub const LOGO_PORTRAIT: &[u8] = include_bytes!("../../assets/logo_portrait.bin");

/// Chroma-key for transparent pixels in [`LOGO_PORTRAIT`] (must match `tools/gen_logo.py`).
pub const LOGO_TRANSPARENT: u16 = rgb565(1, 1, 1);

const ROW_BYTES: usize = FRAME_WIDTH * 2;

/// Copy non-transparent logo pixels into the current UI tile (fill bg separately).
pub fn blit_logo_tile(tile: &mut [u8], tile_y: i32, src: &[u8]) {
    let tile_rows = tile.len() / ROW_BYTES;
    for local_y in 0..tile_rows {
        let screen_y = tile_y + local_y as i32;
        if screen_y < 0 || screen_y >= FRAME_HEIGHT as i32 {
            continue;
        }
        let src_row = screen_y as usize * ROW_BYTES;
        let dst_row = local_y * ROW_BYTES;
        if src_row + ROW_BYTES > src.len() || dst_row + ROW_BYTES > tile.len() {
            continue;
        }
        for x in 0..FRAME_WIDTH {
            let off = x * 2;
            let px = u16::from_be_bytes([src[src_row + off], src[src_row + off + 1]]);
            if px != LOGO_TRANSPARENT {
                let dst_x = pixels::panel_x(x as i32) as usize * 2;
                tile[dst_row + dst_x] = src[src_row + off];
                tile[dst_row + dst_x + 1] = src[src_row + off + 1];
            }
        }
    }
}
