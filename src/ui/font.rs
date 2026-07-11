//! Minimal 8×8 bitmap font (ASCII 32–126).

use alloc::string::String;
use alloc::vec::Vec;

use crate::drivers::frame::{FRAME_HEIGHT, FRAME_WIDTH};

use self::pixels::{fill_rect, set_pixel};

/// Vertical stretch for glyph height and line spacing (6/5 = 1.2×).
const Y_SCALE_NUM: i32 = 6;
const Y_SCALE_DEN: i32 = 5;

/// Named font styles from `ui.json`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontStyle {
    Normal8,
    Bold12,
    Mono20,
}

impl FontStyle {
    pub fn parse(name: &str) -> Self {
        match name {
            "bold12" => Self::Bold12,
            "mono20" => Self::Mono20,
            _ => Self::Normal8,
        }
    }

    fn scale(self) -> u32 {
        match self {
            Self::Normal8 | Self::Bold12 => 1,
            Self::Mono20 => 2,
        }
    }

    fn bold(self) -> bool {
        matches!(self, Self::Bold12)
    }
}

// 8×8 glyphs, 8 bytes per character (row-major, MSB left).
static FONT8X8: [[u8; 8]; 95] = [
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00], // space
    [0x18, 0x3C, 0x3C, 0x18, 0x18, 0x00, 0x18, 0x00], // !
    [0x36, 0x36, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00], // "
    [0x36, 0x36, 0x7F, 0x36, 0x7F, 0x36, 0x36, 0x00], // #
    [0x0C, 0x3E, 0x03, 0x1E, 0x30, 0x1F, 0x0C, 0x00], // $
    [0x00, 0x63, 0x33, 0x18, 0x0C, 0x66, 0x63, 0x00], // %
    [0x1C, 0x36, 0x1C, 0x6E, 0x3B, 0x33, 0x6E, 0x00], // &
    [0x06, 0x06, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00], // '
    [0x18, 0x0C, 0x06, 0x06, 0x06, 0x0C, 0x18, 0x00], // (
    [0x06, 0x0C, 0x18, 0x18, 0x18, 0x0C, 0x06, 0x00], // )
    [0x00, 0x66, 0x3C, 0xFF, 0x3C, 0x66, 0x00, 0x00], // *
    [0x00, 0x0C, 0x0C, 0x3F, 0x0C, 0x0C, 0x00, 0x00], // +
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x06, 0x00], // ,
    [0x00, 0x00, 0x00, 0x3F, 0x00, 0x00, 0x00, 0x00], // -
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C, 0x00], // .
    [0x60, 0x30, 0x18, 0x0C, 0x06, 0x03, 0x01, 0x00], // /
    [0x3E, 0x63, 0x73, 0x7B, 0x6F, 0x67, 0x3E, 0x00], // 0
    [0x0C, 0x0E, 0x0C, 0x0C, 0x0C, 0x0C, 0x3F, 0x00], // 1
    [0x1E, 0x33, 0x30, 0x1C, 0x06, 0x33, 0x3F, 0x00], // 2
    [0x1E, 0x33, 0x30, 0x1C, 0x30, 0x33, 0x1E, 0x00], // 3
    [0x38, 0x3C, 0x36, 0x33, 0x7F, 0x30, 0x78, 0x00], // 4
    [0x3F, 0x03, 0x1F, 0x30, 0x30, 0x33, 0x1E, 0x00], // 5
    [0x1C, 0x06, 0x03, 0x1F, 0x33, 0x33, 0x1E, 0x00], // 6
    [0x3F, 0x33, 0x30, 0x18, 0x0C, 0x0C, 0x0C, 0x00], // 7
    [0x1E, 0x33, 0x33, 0x1E, 0x33, 0x33, 0x1E, 0x00], // 8
    [0x1E, 0x33, 0x33, 0x3E, 0x30, 0x18, 0x0E, 0x00], // 9
    [0x00, 0x0C, 0x0C, 0x00, 0x00, 0x0C, 0x0C, 0x00], // :
    [0x00, 0x0C, 0x0C, 0x00, 0x00, 0x0C, 0x06, 0x00], // ;
    [0x18, 0x0C, 0x06, 0x03, 0x06, 0x0C, 0x18, 0x00], // <
    [0x00, 0x00, 0x3F, 0x00, 0x00, 0x3F, 0x00, 0x00], // =
    [0x06, 0x0C, 0x18, 0x30, 0x18, 0x0C, 0x06, 0x00], // >
    [0x1E, 0x33, 0x30, 0x18, 0x0C, 0x00, 0x0C, 0x00], // ?
    [0x3E, 0x63, 0x7B, 0x7B, 0x7B, 0x03, 0x1E, 0x00], // @
    [0x0C, 0x1E, 0x33, 0x33, 0x3F, 0x33, 0x33, 0x00], // A
    [0x3F, 0x66, 0x66, 0x3E, 0x66, 0x66, 0x3F, 0x00], // B
    [0x3C, 0x66, 0x03, 0x03, 0x03, 0x66, 0x3C, 0x00], // C
    [0x1F, 0x36, 0x66, 0x66, 0x66, 0x36, 0x1F, 0x00], // D
    [0x7F, 0x46, 0x16, 0x1E, 0x16, 0x46, 0x7F, 0x00], // E
    [0x7F, 0x46, 0x16, 0x1E, 0x16, 0x06, 0x0F, 0x00], // F
    [0x3C, 0x66, 0x03, 0x03, 0x73, 0x66, 0x7C, 0x00], // G
    [0x33, 0x33, 0x33, 0x3F, 0x33, 0x33, 0x33, 0x00], // H
    [0x1E, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x1E, 0x00], // I
    [0x78, 0x30, 0x30, 0x30, 0x33, 0x33, 0x1E, 0x00], // J
    [0x67, 0x66, 0x36, 0x1E, 0x36, 0x66, 0x67, 0x00], // K
    [0x0F, 0x06, 0x06, 0x06, 0x46, 0x66, 0x7F, 0x00], // L
    [0x63, 0x77, 0x7F, 0x7F, 0x6B, 0x63, 0x63, 0x00], // M
    [0x63, 0x67, 0x6F, 0x7B, 0x73, 0x63, 0x63, 0x00], // N
    [0x1C, 0x36, 0x63, 0x63, 0x63, 0x36, 0x1C, 0x00], // O
    [0x3F, 0x66, 0x66, 0x3E, 0x06, 0x06, 0x0F, 0x00], // P
    [0x1E, 0x33, 0x33, 0x33, 0x3B, 0x1E, 0x38, 0x00], // Q
    [0x3F, 0x66, 0x66, 0x3E, 0x36, 0x66, 0x67, 0x00], // R
    [0x1E, 0x33, 0x07, 0x0E, 0x38, 0x33, 0x1E, 0x00], // S
    [0x3F, 0x2D, 0x0C, 0x0C, 0x0C, 0x0C, 0x1E, 0x00], // T
    [0x33, 0x33, 0x33, 0x33, 0x33, 0x33, 0x3F, 0x00], // U
    [0x33, 0x33, 0x33, 0x33, 0x33, 0x1E, 0x0C, 0x00], // V
    [0x63, 0x63, 0x63, 0x6B, 0x7F, 0x77, 0x63, 0x00], // W
    [0x63, 0x63, 0x36, 0x1C, 0x1C, 0x36, 0x63, 0x00], // X
    [0x33, 0x33, 0x33, 0x1E, 0x0C, 0x0C, 0x1E, 0x00], // Y
    [0x7F, 0x63, 0x31, 0x18, 0x4C, 0x66, 0x7F, 0x00], // Z
    [0x1E, 0x06, 0x06, 0x06, 0x06, 0x06, 0x1E, 0x00], // [
    [0x03, 0x06, 0x0C, 0x18, 0x30, 0x60, 0x40, 0x00], // backslash
    [0x1E, 0x18, 0x18, 0x18, 0x18, 0x18, 0x1E, 0x00], // ]
    [0x08, 0x1C, 0x36, 0x63, 0x00, 0x00, 0x00, 0x00], // ^
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF], // _
    [0x0C, 0x0C, 0x18, 0x00, 0x00, 0x00, 0x00, 0x00], // `
    [0x00, 0x00, 0x1E, 0x30, 0x3E, 0x33, 0x6E, 0x00], // a
    [0x07, 0x06, 0x06, 0x3E, 0x66, 0x66, 0x3B, 0x00], // b
    [0x00, 0x00, 0x1E, 0x33, 0x03, 0x33, 0x1E, 0x00], // c
    [0x38, 0x30, 0x30, 0x3e, 0x33, 0x33, 0x6E, 0x00], // d
    [0x00, 0x00, 0x1E, 0x33, 0x3f, 0x03, 0x1E, 0x00], // e
    [0x1C, 0x36, 0x06, 0x0f, 0x06, 0x06, 0x0F, 0x00], // f
    [0x00, 0x00, 0x6E, 0x33, 0x33, 0x3E, 0x30, 0x1F], // g
    [0x07, 0x06, 0x36, 0x6E, 0x66, 0x66, 0x67, 0x00], // h
    [0x0C, 0x00, 0x0E, 0x0C, 0x0C, 0x0C, 0x1E, 0x00], // i
    [0x30, 0x00, 0x30, 0x30, 0x30, 0x33, 0x33, 0x1E], // j
    [0x07, 0x06, 0x66, 0x36, 0x1E, 0x36, 0x67, 0x00], // k
    [0x0E, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x1E, 0x00], // l
    [0x00, 0x00, 0x33, 0x7F, 0x7F, 0x6B, 0x63, 0x00], // m
    [0x00, 0x00, 0x1F, 0x33, 0x33, 0x33, 0x33, 0x00], // n
    [0x00, 0x00, 0x1E, 0x33, 0x33, 0x33, 0x1E, 0x00], // o
    [0x00, 0x00, 0x3B, 0x66, 0x66, 0x3E, 0x06, 0x0F], // p
    [0x00, 0x00, 0x6E, 0x33, 0x33, 0x3E, 0x30, 0x78], // q
    [0x00, 0x00, 0x3B, 0x6E, 0x66, 0x06, 0x0F, 0x00], // r
    [0x00, 0x00, 0x3E, 0x03, 0x1E, 0x30, 0x1F, 0x00], // s
    [0x08, 0x0C, 0x3E, 0x0C, 0x0C, 0x2C, 0x18, 0x00], // t
    [0x00, 0x00, 0x33, 0x33, 0x33, 0x33, 0x6E, 0x00], // u
    [0x00, 0x00, 0x33, 0x33, 0x33, 0x1E, 0x0C, 0x00], // v
    [0x00, 0x00, 0x63, 0x6B, 0x7F, 0x7F, 0x36, 0x00], // w
    [0x00, 0x00, 0x63, 0x36, 0x1C, 0x36, 0x63, 0x00], // x
    [0x00, 0x00, 0x33, 0x33, 0x33, 0x3E, 0x30, 0x1F], // y
    [0x00, 0x00, 0x3F, 0x19, 0x0C, 0x26, 0x3F, 0x00], // z
    [0x38, 0x0C, 0x0C, 0x07, 0x0C, 0x0C, 0x38, 0x00], // {
    [0x18, 0x18, 0x18, 0x00, 0x18, 0x18, 0x18, 0x00], // |
    [0x07, 0x0C, 0x0C, 0x38, 0x0C, 0x0C, 0x07, 0x00], // }
    [0x6E, 0x3B, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00], // ~
];

fn glyph_index(ch: char) -> Option<usize> {
    let code = ch as u32;
    if (32..=126).contains(&code) {
        Some((code - 32) as usize)
    } else {
        None
    }
}

pub fn text_width(text: &str, style: FontStyle) -> i32 {
    let spacing = char_spacing(style);
    let chars = text.chars().count() as i32;
    if chars == 0 {
        0
    } else {
        chars * spacing - style.scale() as i32
    }
}

pub fn draw_text(data: &mut [u8], x: i32, mut y: i32, text: &str, color: u16, style: FontStyle) {
    let scale = style.scale() as i32;
    let bold = style.bold();
    let spacing = char_spacing(style);
    let vstep = line_spacing(style);

    // ILI9225 at 0x1030 scans rows right-to-left: draw glyphs LTR but place chars
    // from high buffer x downward so the string reads correctly on the panel.
    // Logical x is the left visual edge → anchor col 7 (widest buffer x) at that point.
    let glyph_left = 7 * scale + if bold { 1 } else { 0 };
    for line in text.split('\n') {
        let mut cx = FRAME_WIDTH as i32 - 1 - x - glyph_left;
        for ch in line.chars() {
            draw_char(data, cx, y, ch, color, scale, bold);
            cx -= spacing;
        }
        y += vstep;
    }
}

/// Draw `text` inside a box: word-wrap to `max_w`, clip to `max_h`, ellipsis if truncated.
pub fn draw_text_box(
    data: &mut [u8],
    x: i32,
    y: i32,
    max_w: i32,
    max_h: i32,
    text: &str,
    color: u16,
    style: FontStyle,
) -> i32 {
    if max_w <= 0 || max_h <= 0 {
        return y;
    }

    let vstep = line_spacing(style);
    let max_lines = (max_h / vstep).max(1) as usize;
    let mut lines = wrap_lines_px(text, max_w.max(1), style);

    let truncated = lines.len() > max_lines;
    if truncated {
        lines.truncate(max_lines);
        if let Some(last) = lines.last_mut() {
            truncate_with_ellipsis(last, max_w, style);
        }
    }

    let mut cy = y;
    for line in &lines {
        if cy + vstep > y + max_h {
            break;
        }
        draw_text(data, x, cy, line, color, style);
        cy += vstep;
    }
    cy
}

/// Word-wrap `text` within `max_width` pixels; returns the y position after the last line.
pub fn draw_text_wrapped(
    data: &mut [u8],
    x: i32,
    y: i32,
    text: &str,
    max_width: i32,
    color: u16,
    style: FontStyle,
) -> i32 {
    let max_h = FRAME_HEIGHT as i32 - y;
    draw_text_box(data, x, y, max_width, max_h, text, color, style)
}

pub fn char_spacing(style: FontStyle) -> i32 {
    let scale = style.scale() as i32;
    8 * scale + scale
}

pub fn line_spacing(style: FontStyle) -> i32 {
    glyph_height(style.scale() as i32) + style.scale() as i32
}

fn glyph_height(scale: i32) -> i32 {
    (8 * scale * Y_SCALE_NUM + Y_SCALE_DEN - 1) / Y_SCALE_DEN
}

fn truncate_with_ellipsis(line: &mut String, max_w: i32, style: FontStyle) {
    const ELLIPSIS: &str = "...";
    if text_width(line, style) <= max_w {
        return;
    }
    let ell_w = text_width(ELLIPSIS, style);
    while !line.is_empty() && text_width(line, style) + ell_w > max_w {
        line.pop();
        while !line.is_empty() && !line.is_char_boundary(line.len()) {
            line.pop();
        }
    }
    line.push_str(ELLIPSIS);
}

fn wrap_lines_px(text: &str, max_w: i32, style: FontStyle) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        if paragraph.is_empty() {
            continue;
        }
        wrap_paragraph_px(paragraph, max_w, style, &mut lines);
    }
    if lines.is_empty() && !text.is_empty() {
        wrap_paragraph_px(text, max_w, style, &mut lines);
    }
    lines
}

fn wrap_paragraph_px(paragraph: &str, max_w: i32, style: FontStyle, lines: &mut Vec<String>) {
    let mut current = String::new();

    for word in paragraph.split_whitespace() {
        push_word(word, max_w, style, &mut current, lines);
    }

    if !current.is_empty() {
        lines.push(current);
    }
}

fn push_word(
    word: &str,
    max_w: i32,
    style: FontStyle,
    current: &mut String,
    lines: &mut Vec<String>,
) {
    if text_width(word, style) <= max_w {
        if current.is_empty() {
            current.push_str(word);
        } else {
            let candidate = alloc::format!("{current} {word}");
            if text_width(&candidate, style) <= max_w {
                *current = candidate;
            } else {
                lines.push(core::mem::take(current));
                current.push_str(word);
            }
        }
        return;
    }

    if !current.is_empty() {
        lines.push(core::mem::take(current));
    }

    let mut chunk = String::new();
    for ch in word.chars() {
        let next = alloc::format!("{chunk}{ch}");
        if text_width(&next, style) <= max_w {
            chunk = next;
        } else {
            if !chunk.is_empty() {
                lines.push(chunk);
            }
            chunk = String::new();
            chunk.push(ch);
        }
    }
    if !chunk.is_empty() {
        *current = chunk;
    }
}

#[allow(dead_code)]
fn wrap_lines(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();

    for word in text.split_whitespace() {
        if word.len() > max_chars {
            if !current.is_empty() {
                lines.push(core::mem::take(&mut current));
            }
            let mut start = 0;
            while start < word.len() {
                let mut end = (start + max_chars).min(word.len());
                while end > start && !word.is_char_boundary(end) {
                    end -= 1;
                }
                if end == start {
                    end = start
                        + word[start..]
                            .chars()
                            .next()
                            .map(|c| c.len_utf8())
                            .unwrap_or(1);
                }
                lines.push(word[start..end].into());
                start = end;
            }
            continue;
        }

        if current.is_empty() {
            current.push_str(word);
        } else if current.len() + 1 + word.len() <= max_chars {
            current.push(' ');
            current.push_str(word);
        } else {
            lines.push(core::mem::take(&mut current));
            current.push_str(word);
        }
    }

    if !current.is_empty() {
        lines.push(current);
    }

    lines
}

fn draw_char(data: &mut [u8], x: i32, y: i32, ch: char, color: u16, scale: i32, bold: bool) {
    let Some(idx) = glyph_index(ch) else {
        return;
    };
    let glyph = &FONT8X8[idx];
    let gh = glyph_height(scale);

    for row in 0..8i32 {
        let bits = glyph[row as usize];
        let row_y = y + (row * gh) / 8;
        let row_h = ((row + 1) * gh) / 8 - (row * gh) / 8;
        for col in 0..8 {
            if bits & (0x80 >> col) == 0 {
                continue;
            }
            let px = x + col as i32 * scale;
            if scale == 1 && row_h <= 1 {
                set_pixel(data, px, row_y, color);
                if bold {
                    set_pixel(data, px + 1, row_y, color);
                }
            } else {
                fill_rect(data, px, row_y, scale as u32, row_h.max(1) as u32, color);
                if bold {
                    fill_rect(
                        data,
                        px + scale,
                        row_y,
                        scale as u32,
                        row_h.max(1) as u32,
                        color,
                    );
                }
            }
        }
    }
}

pub mod pixels {
    use core::sync::atomic::{AtomicI32, Ordering};

    use super::*;

    static VIEWPORT_Y: AtomicI32 = AtomicI32::new(0);

    pub fn set_viewport_y(y: i32) {
        VIEWPORT_Y.store(y, Ordering::Relaxed);
    }

    pub fn viewport_y() -> i32 {
        VIEWPORT_Y.load(Ordering::Relaxed)
    }

    pub fn set_pixel(data: &mut [u8], x: i32, y: i32, color: u16) {
        if x < 0 || y < 0 || x >= FRAME_WIDTH as i32 || y >= FRAME_HEIGHT as i32 {
            return;
        }
        let local_y = y - viewport_y();
        let rows = data.len() / (FRAME_WIDTH * 2);
        if local_y < 0 || local_y >= rows as i32 {
            return;
        }
        let idx = (local_y as usize * FRAME_WIDTH + x as usize) * 2;
        let [hi, lo] = color.to_be_bytes();
        data[idx] = hi;
        data[idx + 1] = lo;
    }

    pub fn fill_rect(data: &mut [u8], x: i32, y: i32, w: u32, h: u32, color: u16) {
        for dy in 0..h {
            for dx in 0..w {
                set_pixel(data, x + dx as i32, y + dy as i32, color);
            }
        }
    }

    pub fn fill_screen(data: &mut [u8], color: u16) {
        let [hi, lo] = color.to_be_bytes();
        let pattern = u64::from_be_bytes([hi, lo, hi, lo, hi, lo, hi, lo]);
        let pattern_bytes = pattern.to_be_bytes();
        let mut i = 0;
        while i + 8 <= data.len() {
            data[i..i + 8].copy_from_slice(&pattern_bytes);
            i += 8;
        }
        while i < data.len() {
            data[i] = hi;
            data[i + 1] = lo;
            i += 2;
        }
    }
}
