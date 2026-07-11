//! Parse `#RRGGBB` colors into RGB565.

use crate::drivers::ili9225::commands::rgb565;

pub fn parse_hex(s: &str) -> Option<u16> {
    let hex = s.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(rgb565(r, g, b))
}
