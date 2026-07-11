//! Boot / provisioning screens — design-system layout on all four panels.

use alloc::string::String;

use crate::drivers::frame::{self, FrameBuffer, FRAME_HEIGHT, FRAME_WIDTH, TILE_HEIGHT};
use crate::drivers::ili9225::Ili9225;
use crate::drivers::spi_dma::DisplayBus;
use crate::ui::components::{draw_divider, draw_panel, draw_progress};
use crate::ui::font::pixels::{fill_rect, fill_screen};
use crate::ui::font::{self, FontStyle};
use crate::ui::primitives::{draw_circle, draw_line, draw_tick, fill_circle};
use crate::ui::theme::layout::{ACCENT_BAR_H, CONTENT_W, GAP, MARGIN_H, MARGIN_V, PROGRESS_H};
use crate::ui::theme::Theme;

const SPINNER_CX: i32 = 88;
const SPINNER_CY: i32 = 112;
const SPINNER_R: i32 = 26;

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

/// Solid dark frame on every panel — call right after display init to avoid white flash.
pub fn blank_all_dark<B: DisplayBus>(displays: &mut [Ili9225<B>; 4]) {
    let theme = Theme::DEFAULT;
    for y in (0..FRAME_HEIGHT).step_by(TILE_HEIGHT) {
        crate::ui::font::pixels::set_viewport_y(y as i32);
        frame::with_ui_frame(|frame| {
            fill_screen(&mut frame.data, theme.bg);
            blit_all(displays, frame);
        });
    }
    crate::ui::font::pixels::set_viewport_y(0);
}

pub fn show_all<B: DisplayBus>(displays: &mut [Ili9225<B>; 4]) {
    draw_info_screen(
        displays,
        "Setup required",
        InfoAccent::Accent,
        "Connect to Bluetooth",
        "Device name: espdisplay",
        "Use the app to configure WiFi.",
        0,
    );
    log::info!("setup screen blitted to all displays");
}

pub fn show_retry<B: DisplayBus>(displays: &mut [Ili9225<B>; 4]) {
    draw_info_screen(
        displays,
        "WiFi failed",
        InfoAccent::Warning,
        "Could not connect",
        "Saved credentials did not work.",
        "Connect to espdisplay via Bluetooth to try again.",
        0,
    );
    log::info!("wifi retry setup screen blitted");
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
    ssid: &str,
    phase: WifiBootPhase,
    tick: u32,
    mask: &[bool; 4],
) {
    for tile_y in (0..FRAME_HEIGHT).step_by(TILE_HEIGHT) {
        crate::ui::font::pixels::set_viewport_y(tile_y as i32);
        let theme = Theme::DEFAULT;
        frame::with_ui_frame(|frame| {
            fill_screen(&mut frame.data, theme.bg);

            fill_rect(
                &mut frame.data,
                0,
                0,
                CONTENT_W + (MARGIN_H as u32) * 2,
                ACCENT_BAR_H,
                theme.accent,
            );

            draw_panel(
                &mut frame.data,
                MARGIN_H,
                MARGIN_V + 4,
                CONTENT_W,
                40,
                &theme,
                true,
            );

            font::draw_text_box(
                &mut frame.data,
                MARGIN_H + 10,
                MARGIN_V + 10,
                136,
                12,
                "Connecting",
                theme.text_primary,
                FontStyle::Bold12,
            );
            let ssid_line = truncate_ssid(ssid);
            font::draw_text_box(
                &mut frame.data,
                MARGIN_H + 10,
                MARGIN_V + 26,
                136,
                10,
                &ssid_line,
                theme.text_secondary,
                FontStyle::Normal8,
            );

            if phase == WifiBootPhase::Done {
                draw_success_pulse(&mut frame.data, SPINNER_CX, SPINNER_CY, tick, &theme);
            } else {
                draw_arc_spinner(
                    &mut frame.data,
                    SPINNER_CX,
                    SPINNER_CY,
                    SPINNER_R,
                    tick,
                    &theme,
                );
                draw_wifi_rings(&mut frame.data, SPINNER_CX, SPINNER_CY, tick, &theme);
            }

            let status_y = SPINNER_CY + SPINNER_R + 12;
            font::draw_text_box(
                &mut frame.data,
                MARGIN_H,
                status_y,
                CONTENT_W as i32,
                10,
                loader_status(phase, tick),
                theme.text_muted,
                FontStyle::Normal8,
            );

            draw_phase_steps(
                &mut frame.data,
                MARGIN_H,
                170,
                CONTENT_W,
                phase,
                tick,
                &theme,
            );

            draw_divider(&mut frame.data, MARGIN_H, 186, CONTENT_W, &theme);

            let progress = phase_progress(phase, tick);
            draw_progress(
                &mut frame.data,
                MARGIN_H,
                196,
                CONTENT_W,
                PROGRESS_H,
                progress,
                &theme,
            );

            blit_masked(displays, frame, mask);
        });
    }
    crate::ui::font::pixels::set_viewport_y(0);
}

fn loader_status(phase: WifiBootPhase, tick: u32) -> &'static str {
    match phase {
        WifiBootPhase::Radio => match (tick / 18) % 2 {
            0 => "Radio...",
            _ => "Settings...",
        },
        WifiBootPhase::Joining => match (tick / 22) % 3 {
            0 => "Scanning...",
            1 => "Joining...",
            _ => "Auth...",
        },
        WifiBootPhase::Online => match (tick / 28) % 2 {
            0 => "Online...",
            _ => "Time sync...",
        },
        WifiBootPhase::Loading => "Starting...",
        WifiBootPhase::Done => "Ready",
    }
}

fn truncate_ssid(ssid: &str) -> String {
    const MAX: usize = 16;
    if ssid.len() <= MAX {
        return String::from(ssid);
    }
    let mut end = MAX.saturating_sub(1);
    while end > 0 && !ssid.is_char_boundary(end) {
        end -= 1;
    }
    alloc::format!("{}…", &ssid[..end])
}

fn phase_progress(phase: WifiBootPhase, tick: u32) -> i32 {
    let base = match phase {
        WifiBootPhase::Radio => 6,
        WifiBootPhase::Joining => 28,
        WifiBootPhase::Online => 58,
        WifiBootPhase::Loading => 82,
        WifiBootPhase::Done => 100,
    };
    if phase == WifiBootPhase::Done {
        return 100;
    }
    let cap = match phase {
        WifiBootPhase::Radio => 22,
        WifiBootPhase::Joining => 52,
        WifiBootPhase::Online => 78,
        WifiBootPhase::Loading => 98,
        WifiBootPhase::Done => 100,
    };
    let wobble = ((tick % 24) as i32) * 2;
    (base + wobble).min(cap)
}

fn draw_phase_steps(
    data: &mut [u8],
    x: i32,
    y: i32,
    w: u32,
    phase: WifiBootPhase,
    tick: u32,
    theme: &Theme,
) {
    let steps = [
        WifiBootPhase::Radio,
        WifiBootPhase::Joining,
        WifiBootPhase::Online,
        WifiBootPhase::Loading,
    ];
    let gap = 28i32;
    let start_x = x + (w as i32 - gap * 3) / 2;

    for (i, step) in steps.iter().enumerate() {
        let cx = start_x + i as i32 * gap;
        let done = phase_index(phase) > phase_index(*step);
        let current = phase == *step || (phase == WifiBootPhase::Done && i == 3);

        if done || phase == WifiBootPhase::Done {
            fill_circle(data, cx, y, 4, theme.success);
        } else if current {
            let pulse = if (tick % 16) < 8 { 5 } else { 4 };
            fill_circle(data, cx, y, pulse, theme.accent);
            draw_circle(data, cx, y, pulse + 2, theme.accent_dim);
        } else {
            fill_circle(data, cx, y, 3, theme.border_subtle);
        }
    }
}

fn phase_index(phase: WifiBootPhase) -> u8 {
    match phase {
        WifiBootPhase::Radio => 0,
        WifiBootPhase::Joining => 1,
        WifiBootPhase::Online => 2,
        WifiBootPhase::Loading => 3,
        WifiBootPhase::Done => 4,
    }
}

fn draw_arc_spinner(data: &mut [u8], cx: i32, cy: i32, radius: i32, tick: u32, theme: &Theme) {
    let segments = 12;
    let head = (tick % segments as u32) as i32;
    for trail in 0..segments {
        let seg = (head - trail).rem_euclid(segments);
        let color = match trail {
            0 => theme.accent,
            1 => theme.accent_dim,
            2 => theme.border,
            _ => theme.border_subtle,
        };
        let deg = seg * 30;
        draw_tick(
            data,
            cx,
            cy,
            radius - 6,
            radius,
            deg,
            color,
            if trail == 0 { 3 } else { 2 },
        );
    }
}

fn draw_wifi_rings(data: &mut [u8], cx: i32, cy: i32, tick: u32, theme: &Theme) {
    let pulse = (tick % 20) as i32;
    let inner = 6 + pulse / 8;
    fill_circle(data, cx, cy, inner, theme.accent);

    let ring = 10 + (pulse % 10);
    draw_circle(data, cx, cy, ring, theme.border);
    if pulse > 10 {
        draw_circle(data, cx, cy, ring + 4, theme.border_subtle);
    }
}

fn draw_success_pulse(data: &mut [u8], cx: i32, cy: i32, tick: u32, theme: &Theme) {
    let pulse = (tick % 12) as i32;
    let glow_r = 18 + pulse / 3;
    draw_circle(data, cx, cy, glow_r, theme.success);
    fill_circle(data, cx, cy, 16, theme.success);
    draw_line(data, cx - 7, cy + 1, cx - 1, cy + 8, theme.bg, 2);
    draw_line(data, cx - 1, cy + 8, cx + 9, cy - 7, theme.bg, 2);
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
                draw_arc_spinner(
                    &mut frame.data,
                    SPINNER_CX,
                    SPINNER_CY,
                    SPINNER_R,
                    tick,
                    &theme,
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
