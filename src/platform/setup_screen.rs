//! Boot / provisioning screens — neutral loader + themed info panels.

use alloc::string::String;

use crate::drivers::frame::{self, FrameBuffer, FRAME_HEIGHT, FRAME_WIDTH, TILE_HEIGHT};
use crate::drivers::ili9225::commands::rgb565;
use crate::drivers::ili9225::Ili9225;
use crate::drivers::spi_dma::DisplayBus;
use crate::ui::brand::{self, LOGO_PORTRAIT};
use crate::ui::components::{draw_divider, draw_panel};
use crate::ui::font::pixels::{fill_rect, fill_screen};
use crate::ui::font::{self, FontStyle};
use crate::ui::primitives::{draw_circle, draw_line, draw_tick, fill_circle};
use crate::ui::theme::layout::{ACCENT_BAR_H, CONTENT_W, GAP, MARGIN_H, MARGIN_V};
use crate::ui::theme::Theme;

const SPINNER_CX: i32 = 88;
const SPINNER_CY: i32 = 112;
const SPINNER_R: i32 = 28;

/// Boot loader palette — dashdock brand surface, not hub theme.
const BRAND_BG: u16 = rgb565(11, 15, 20);
const SPINNER_HEAD: u16 = rgb565(255, 255, 255);
const SPINNER_TRAIL_BRIGHT: u16 = rgb565(190, 190, 190);
const SPINNER_TRAIL_MID: u16 = rgb565(110, 110, 110);
const SPINNER_TRAIL_DIM: u16 = rgb565(48, 48, 48);
const SPINNER_SEGMENTS: i32 = 24;
const LOADER_SPINNER_CX: i32 = 88;
const LOADER_SPINNER_CY: i32 = 198;
const LOADER_SPINNER_R: i32 = 14;

/// Unified WiFi boot loader — one screen from radio start through app handoff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WifiBootPhase {
    Radio,
    Joining,
    Online,
    Loading,
    Done,
}

pub struct WifiBootLoader {
    ssid: String,
    phase: WifiBootPhase,
    tick: u32,
}

impl WifiBootLoader {
    pub fn new(ssid: &str) -> Self {
        Self {
            ssid: String::from(ssid),
            phase: WifiBootPhase::Radio,
            tick: 0,
        }
    }

    pub fn set_phase(&mut self, phase: WifiBootPhase) {
        if self.phase != phase {
            self.phase = phase;
        }
    }

    pub fn phase(&self) -> WifiBootPhase {
        self.phase
    }

    pub fn tick<B: DisplayBus>(&mut self, displays: &mut [Ili9225<B>; 4]) {
        self.tick_masked(displays, &[true; 4]);
    }

    /// Animate loader only on panels where `mask[i]` is true.
    pub fn tick_masked<B: DisplayBus>(&mut self, displays: &mut [Ili9225<B>; 4], mask: &[bool; 4]) {
        draw_wifi_loader_frame(displays, &self.ssid, self.phase, self.tick, mask);
        self.tick = self.tick.wrapping_add(1);
    }
}

/// Solid black frame on every panel — call right after display init to avoid white flash.
pub fn blank_all_dark<B: DisplayBus>(displays: &mut [Ili9225<B>; 4]) {
    for y in (0..FRAME_HEIGHT).step_by(TILE_HEIGHT) {
        crate::ui::font::pixels::set_viewport_y(y as i32);
        frame::with_ui_frame(|frame| {
            fill_screen(&mut frame.data, BRAND_BG);
            blit_all(displays, frame);
        });
    }
    crate::ui::font::pixels::set_viewport_y(0);
}

pub fn show_all<B: DisplayBus>(displays: &mut [Ili9225<B>; 4]) {
    draw_provisioning_screen(displays);
    log::info!("setup screen blitted to all displays");
}

pub fn show_retry<B: DisplayBus>(displays: &mut [Ili9225<B>; 4]) {
    draw_provisioning_screen(displays);
    log::info!("provisioning screen blitted");
}

pub fn show_connecting<B: DisplayBus>(displays: &mut [Ili9225<B>; 4], ssid: &str) {
    let mut loader = WifiBootLoader::new(ssid);
    loader.tick(displays);
}

/// Legacy hook — prefer [`WifiBootLoader`].
pub fn show_connecting_frame<B: DisplayBus>(
    displays: &mut [Ili9225<B>; 4],
    ssid: &str,
    tick: u32,
    _status: &str,
) {
    let phase = if tick >= 80 {
        WifiBootPhase::Online
    } else if tick >= 4 {
        WifiBootPhase::Joining
    } else {
        WifiBootPhase::Radio
    };
    draw_wifi_loader_frame(displays, ssid, phase, tick, &[true; 4]);
}

pub fn show_boot_error<B: DisplayBus>(displays: &mut [Ili9225<B>; 4], message: &str) {
    draw_info_screen(
        displays,
        "Boot error",
        InfoAccent::Danger,
        message,
        "",
        "",
        0,
    );
    log::error!("boot error screen: {}", message);
}

fn draw_wifi_loader_frame<B: DisplayBus>(
    displays: &mut [Ili9225<B>; 4],
    _ssid: &str,
    phase: WifiBootPhase,
    tick: u32,
    mask: &[bool; 4],
) {
    for tile_y in (0..FRAME_HEIGHT).step_by(TILE_HEIGHT) {
        crate::ui::font::pixels::set_viewport_y(tile_y as i32);
        frame::with_ui_frame(|frame| {
            fill_screen(&mut frame.data, BRAND_BG);
            brand::blit_logo_tile(&mut frame.data, tile_y as i32, LOGO_PORTRAIT);

            if phase == WifiBootPhase::Done {
                draw_neutral_success(
                    &mut frame.data,
                    LOADER_SPINNER_CX,
                    LOADER_SPINNER_CY,
                    tick,
                );
            } else {
                draw_neutral_spinner(
                    &mut frame.data,
                    LOADER_SPINNER_CX,
                    LOADER_SPINNER_CY,
                    LOADER_SPINNER_R,
                    tick,
                );
            }

            blit_masked(displays, frame, mask);
        });
    }
    crate::ui::font::pixels::set_viewport_y(0);
}

/// Smooth arc spinner — white head with gray trail on black.
fn draw_neutral_spinner(data: &mut [u8], cx: i32, cy: i32, radius: i32, tick: u32) {
    let head = ((tick as i32).wrapping_mul(4)) % SPINNER_SEGMENTS;
    for trail in 0..SPINNER_SEGMENTS {
        let seg = (head - trail).rem_euclid(SPINNER_SEGMENTS);
        let color = match trail {
            0 => SPINNER_HEAD,
            1..=2 => SPINNER_TRAIL_BRIGHT,
            3..=8 => SPINNER_TRAIL_MID,
            9..=14 => SPINNER_TRAIL_DIM,
            _ => continue,
        };
        let deg = seg * (360 / SPINNER_SEGMENTS);
        let width = if trail == 0 { 3 } else { 2 };
        draw_tick(
            data,
            cx,
            cy,
            radius - 10,
            radius,
            deg,
            color,
            width,
        );
    }
}

fn draw_neutral_success(data: &mut [u8], cx: i32, cy: i32, tick: u32) {
    let pulse = (tick % 10) as i32;
    let glow_r = 16 + pulse / 2;
    draw_circle(data, cx, cy, glow_r, SPINNER_TRAIL_MID);
    fill_circle(data, cx, cy, 14, SPINNER_HEAD);
    draw_line(data, cx - 4, cy + 1, cx - 1, cy + 5, BRAND_BG, 2);
    draw_line(data, cx - 1, cy + 5, cx + 6, cy - 4, BRAND_BG, 2);
}

/// Welcoming BLE provisioning screen — always neon, never alarming.
fn draw_provisioning_screen<B: DisplayBus>(displays: &mut [Ili9225<B>; 4]) {
    const TITLE: &str = "Setup required";
    const BODY: &str = "Please setup the device using the app";

    let theme = Theme::NEON;
    for tile_y in (0..FRAME_HEIGHT).step_by(TILE_HEIGHT) {
        crate::ui::font::pixels::set_viewport_y(tile_y as i32);
        frame::with_ui_frame(|frame| {
            fill_screen(&mut frame.data, BRAND_BG);
            brand::blit_logo_tile(&mut frame.data, tile_y as i32, LOGO_PORTRAIT);

            draw_panel(
                &mut frame.data,
                MARGIN_H,
                148,
                CONTENT_W,
                58,
                &theme,
                true,
            );

            let title_x = centered_text_x(TITLE, FontStyle::Bold12);
            font::draw_text_box(
                &mut frame.data,
                title_x,
                156,
                CONTENT_W as i32,
                16,
                TITLE,
                theme.accent,
                FontStyle::Bold12,
            );

            draw_divider(
                &mut frame.data,
                MARGIN_H + 8,
                176,
                CONTENT_W - 16,
                &theme,
            );

            font::draw_text_box(
                &mut frame.data,
                MARGIN_H + 8,
                184,
                (CONTENT_W - 16) as i32,
                28,
                BODY,
                theme.text_primary,
                FontStyle::Normal8,
            );

            blit_all(displays, frame);
        });
    }
    crate::ui::font::pixels::set_viewport_y(0);
}

fn centered_text_x(text: &str, style: FontStyle) -> i32 {
    (FRAME_WIDTH as i32 - font::text_width(text, style)) / 2
}

fn draw_info_screen<B: DisplayBus>(
    displays: &mut [Ili9225<B>; 4],
    title: &str,
    accent: InfoAccent,
    line1: &str,
    line2: &str,
    line3: &str,
    tick: u32,
) {
    for tile_y in (0..FRAME_HEIGHT).step_by(TILE_HEIGHT) {
        crate::ui::font::pixels::set_viewport_y(tile_y as i32);
        let theme = Theme::DEFAULT;
        frame::with_ui_frame(|frame| {
            fill_screen(&mut frame.data, theme.bg);

            let bar_color = match accent {
                InfoAccent::Accent => theme.accent,
                InfoAccent::Warning => theme.warning,
                InfoAccent::Danger => theme.danger,
            };
            fill_rect(
                &mut frame.data,
                0,
                0,
                CONTENT_W + (MARGIN_H as u32) * 2,
                ACCENT_BAR_H,
                bar_color,
            );

            draw_panel(
                &mut frame.data,
                MARGIN_H,
                MARGIN_V + 4,
                CONTENT_W,
                36,
                &theme,
                true,
            );

            let title_color = match accent {
                InfoAccent::Accent => theme.accent,
                InfoAccent::Warning => theme.warning,
                InfoAccent::Danger => theme.danger,
            };

            font::draw_text_box(
                &mut frame.data,
                MARGIN_H + 10,
                MARGIN_V + 12,
                136,
                16,
                title,
                title_color,
                FontStyle::Bold12,
            );

            let content_w = CONTENT_W as i32;
            let body_max_h = FRAME_HEIGHT as i32 - (MARGIN_V + 52) - 8;
            let mut y = MARGIN_V + 52;

            if !line1.is_empty() {
                y = font::draw_text_box(
                    &mut frame.data,
                    MARGIN_H,
                    y,
                    content_w,
                    body_max_h / 3,
                    line1,
                    theme.text_primary,
                    FontStyle::Normal8,
                );
                y += GAP;
            }
            if !line2.is_empty() {
                y = font::draw_text_box(
                    &mut frame.data,
                    MARGIN_H,
                    y,
                    content_w,
                    body_max_h / 3,
                    line2,
                    theme.text_secondary,
                    FontStyle::Normal8,
                );
                y += GAP;
            }
            if !line3.is_empty() {
                font::draw_text_box(
                    &mut frame.data,
                    MARGIN_H,
                    y,
                    content_w,
                    body_max_h / 3,
                    line3,
                    theme.text_muted,
                    FontStyle::Normal8,
                );
            }

            if tick > 0 {
                draw_neutral_spinner(
                    &mut frame.data,
                    SPINNER_CX,
                    SPINNER_CY,
                    SPINNER_R,
                    tick,
                );
            }

            blit_all(displays, frame);
        });
    }
    crate::ui::font::pixels::set_viewport_y(0);
}

fn blit_all<B: DisplayBus>(displays: &mut [Ili9225<B>; 4], frame: &FrameBuffer) {
    blit_masked(displays, frame, &[true; 4]);
}

fn blit_masked<B: DisplayBus>(
    displays: &mut [Ili9225<B>; 4],
    frame: &FrameBuffer,
    mask: &[bool; 4],
) {
    for (display, show) in displays.iter_mut().zip(mask.iter()) {
        if *show {
            let y = crate::ui::font::pixels::viewport_y() as usize;
            let rows = (FRAME_HEIGHT - y).min(TILE_HEIGHT);
            display.blit_rows(y as u16, &frame.data[..rows * FRAME_WIDTH * 2]);
        }
    }
}

enum InfoAccent {
    Accent,
    Warning,
    Danger,
}
