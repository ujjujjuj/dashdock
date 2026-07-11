//! Vector drawing primitives (no assets required).

use super::font::pixels::{fill_rect, set_pixel};

/// Integer trig approximation, scaled ×1024. `deg`: 0 = 3 o'clock, clockwise.
fn trig(deg: i32) -> (i32, i32) {
    let d = deg.rem_euclid(360);
    let (base_deg, cos_sign, sin_sign) = match d {
        0..=90 => (d, 1, 1),
        91..=180 => (180 - d, -1, 1),
        181..=270 => (d - 180, -1, -1),
        _ => (360 - d, 1, -1),
    };
    let t = base_deg as i32;
    let cos_mag = (1024 * (90 - t) + 45) / 90;
    let sin_mag = (1024 * t + 45) / 90;
    (cos_sign * cos_mag, sin_sign * sin_mag)
}

pub fn draw_line(data: &mut [u8], x0: i32, y0: i32, x1: i32, y1: i32, color: u16, width: u32) {
    let dx = (x1 - x0).abs();
    let dy = (y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx - dy;
    let mut x = x0;
    let mut y = y0;

    loop {
        if width <= 1 {
            set_pixel(data, x, y, color);
        } else {
            fill_rect(data, x, y, width, width, color);
        }
        if x == x1 && y == y1 {
            break;
        }
        let e2 = err * 2;
        if e2 > -dy {
            err -= dy;
            x += sx;
        }
        if e2 < dx {
            err += dx;
            y += sy;
        }
    }
}

pub fn draw_circle(data: &mut [u8], cx: i32, cy: i32, r: i32, color: u16) {
    let mut x = 0;
    let mut y = r;
    let mut d = 3 - 2 * r;

    while x <= y {
        plot_circle_points(data, cx, cy, x, y, color);
        if d < 0 {
            d += 4 * x + 6;
        } else {
            d += 4 * (x - y) + 10;
            y -= 1;
        }
        x += 1;
    }
}

fn plot_circle_points(data: &mut [u8], cx: i32, cy: i32, x: i32, y: i32, color: u16) {
    for &(px, py) in &[
        (cx + x, cy + y),
        (cx - x, cy + y),
        (cx + x, cy - y),
        (cx - x, cy - y),
        (cx + y, cy + x),
        (cx - y, cy + x),
        (cx + y, cy - x),
        (cx - y, cy - x),
    ] {
        set_pixel(data, px, py, color);
    }
}

pub fn fill_circle(data: &mut [u8], cx: i32, cy: i32, r: i32, color: u16) {
    for dy in -r..=r {
        let py = cy + dy;
        let dx = isqrt(r * r - dy * dy);
        fill_rect(data, cx - dx, py, (dx * 2 + 1) as u32, 1, color);
    }
}

fn isqrt(n: i32) -> i32 {
    if n <= 0 {
        return 0;
    }
    let mut x = n;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

/// Hand from center; `degrees`: 0 = 12 o'clock, clockwise.
pub fn draw_hand(
    data: &mut [u8],
    cx: i32,
    cy: i32,
    length: i32,
    degrees: i32,
    color: u16,
    width: u32,
) {
    let angle = degrees - 90;
    let (cos, sin) = trig(angle);
    let x1 = cx + (length * cos) / 1024;
    let y1 = cy + (length * sin) / 1024;
    draw_line(data, cx, cy, x1, y1, color, width);
}

pub fn draw_tick(
    data: &mut [u8],
    cx: i32,
    cy: i32,
    r_outer: i32,
    r_inner: i32,
    degrees: i32,
    color: u16,
    width: u32,
) {
    let angle = degrees - 90;
    let (cos, sin) = trig(angle);
    let x0 = cx + (r_inner * cos) / 1024;
    let y0 = cy + (r_inner * sin) / 1024;
    let x1 = cx + (r_outer * cos) / 1024;
    let y1 = cy + (r_outer * sin) / 1024;
    draw_line(data, x0, y0, x1, y1, color, width);
}
