//! Composed UI elements built from primitives + theme.

use super::font::pixels::{fill_rect, set_pixel};
use super::primitives::{draw_circle, draw_hand, draw_tick, fill_circle};
use super::theme::Theme;

/// Header card — same fill as screen bg; outline + accent stripe only (no bright card).
pub fn draw_panel(
    data: &mut [u8],
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    theme: &Theme,
    accent_edge: bool,
) {
    fill_rect(data, x, y, w, h, theme.bg);
    fill_rect(data, x, y, w, 1, theme.border_subtle);
    fill_rect(data, x, y + h as i32 - 1, w, 1, theme.border);
    if accent_edge {
        fill_rect(data, x, y, 3, h, theme.accent);
    } else {
        fill_rect(data, x, y, 1, h, theme.border_subtle);
    }
    fill_rect(data, x + w as i32 - 1, y, 1, h, theme.border_subtle);
}

/// Thin horizontal rule.
pub fn draw_divider(data: &mut [u8], x: i32, y: i32, w: u32, theme: &Theme) {
    fill_rect(data, x, y, w, 1, theme.border_subtle);
}

/// Progress bar (0–100).
pub fn draw_progress(data: &mut [u8], x: i32, y: i32, w: u32, h: u32, percent: i32, theme: &Theme) {
    fill_rect(data, x, y, w, h, theme.border_subtle);
    let pct = percent.clamp(0, 100) as u32;
    let fill_w = (w * pct / 100).max(if pct > 0 { 1 } else { 0 });
    if fill_w > 0 {
        fill_rect(data, x, y, fill_w, h, theme.accent);
    }
}

/// Analog clock face with hour/minute/second hands.
pub fn draw_analog_clock(
    data: &mut [u8],
    cx: i32,
    cy: i32,
    r: i32,
    hour: i32,
    minute: i32,
    second: i32,
    theme: &Theme,
) {
    fill_circle(data, cx, cy, r, theme.surface);
    draw_circle(data, cx, cy, r, theme.border);

    // Panel mirrors buffer X on blit — negate angles so hands move clockwise on screen.
    let mirror = |d: i32| (360 - d).rem_euclid(360);

    for i in 0..12 {
        let deg = mirror(i * 30);
        let outer = r - 2;
        let inner = if i % 3 == 0 { r - 10 } else { r - 6 };
        let w = if i % 3 == 0 { 2 } else { 1 };
        draw_tick(data, cx, cy, outer, inner, deg, theme.text_muted, w);
    }

    let h_deg = mirror((hour % 12) * 30 + (minute * 5) / 10);
    let m_deg = mirror(minute * 6);
    let s_deg = mirror(second * 6);

    draw_hand(data, cx, cy, r * 5 / 10, h_deg, theme.text_primary, 3);
    draw_hand(data, cx, cy, r * 7 / 10, m_deg, theme.text_secondary, 2);
    draw_hand(data, cx, cy, r * 8 / 10, s_deg, theme.accent, 1);

    fill_circle(data, cx, cy, 3, theme.accent);
    set_pixel(data, cx, cy, theme.text_primary);
}
