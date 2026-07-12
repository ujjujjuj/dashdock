//! Render `ui.json` + Rhai bindings into a `FrameBuffer`.

use alloc::string::String;
use alloc::string::ToString;

use rhai::Dynamic;

use crate::drivers::frame::{FrameBuffer, FRAME_HEIGHT, FRAME_WIDTH};

use super::color::parse_hex;
use super::components::{draw_analog_clock, draw_divider, draw_panel, draw_progress};
use super::descriptor::{
    AnalogClockWidget, DividerWidget, PanelWidget, ProgressWidget, TextWidget, UiDescriptor, Widget,
};
use super::font::pixels::{fill_rect, fill_screen};
use super::font::{self, FontStyle};
use super::theme::Theme;

pub struct Renderer;

impl Renderer {
    pub fn draw(frame: &mut FrameBuffer, ui: &UiDescriptor, bindings: &rhai::Map) {
        let theme = Theme::resolve_ui(&ui.theme);
        let bg = resolve_token(&theme, &ui.background)
            .or_else(|| parse_hex(&ui.background))
            .unwrap_or(theme.bg);
        fill_screen(&mut frame.data, bg);

        for widget in &ui.widgets {
            match widget {
                Widget::Text(w) => draw_text_widget(&mut frame.data, &theme, w, bindings),
                Widget::Rect(w) => {
                    let color = resolve_widget_color(
                        &theme,
                        w.color.as_deref(),
                        w.color_bind.as_deref(),
                        bindings,
                    )
                    .unwrap_or(theme.border);
                    fill_rect(&mut frame.data, w.x, w.y, w.w, w.h, color);
                }
                Widget::Panel(w) => draw_panel_widget(&mut frame.data, &theme, w),
                Widget::Divider(w) => draw_divider_widget(&mut frame.data, &theme, w),
                Widget::Progress(w) => draw_progress_widget(&mut frame.data, &theme, w, bindings),
                Widget::AnalogClock(w) => {
                    draw_analog_clock_widget(&mut frame.data, &theme, w, bindings)
                }
            }
        }
    }

    pub fn draw_error(frame: &mut FrameBuffer, title: &str, detail: &str) {
        let theme = Theme::DEFAULT;
        let margin = 12;
        let max_w = FRAME_WIDTH as i32 - margin * 2;
        let max_h = FRAME_HEIGHT as i32 - margin * 2;
        fill_screen(&mut frame.data, theme.surface);
        fill_rect(&mut frame.data, 0, 0, FRAME_WIDTH as u32, 3, theme.danger);
        font::draw_text_box(
            &mut frame.data,
            margin,
            margin,
            max_w,
            24,
            title,
            theme.danger,
            FontStyle::Bold12,
        );
        font::draw_text_box(
            &mut frame.data,
            margin,
            margin + 28,
            max_w,
            max_h - 28,
            detail,
            theme.text_secondary,
            FontStyle::Normal8,
        );
    }
}

fn draw_text_widget(data: &mut [u8], theme: &Theme, w: &TextWidget, bindings: &rhai::Map) {
    let text = binding_string(bindings, &w.bind);
    let color = resolve_widget_color(
        &theme,
        w.color.as_deref(),
        w.color_bind.as_deref(),
        bindings,
    )
    .unwrap_or(theme.text_primary);
    let style = FontStyle::parse(&w.font);
    let max_w =
        w.w.map(|v| v as i32)
            .unwrap_or(FRAME_WIDTH as i32 - w.x - 12)
            .min(FRAME_WIDTH as i32 - w.x);
    let max_h = w
        .max_h
        .map(|v| v as i32)
        .unwrap_or(FRAME_HEIGHT as i32 - w.y - 8)
        .min(FRAME_HEIGHT as i32 - w.y);
    font::draw_text_box(
        data,
        w.x,
        w.y,
        max_w.max(8),
        max_h.max(8),
        &text,
        color,
        style,
    );
}

fn draw_panel_widget(data: &mut [u8], theme: &Theme, w: &PanelWidget) {
    draw_panel(data, w.x, w.y, w.w, w.h, theme, w.accent_edge);
}

fn draw_divider_widget(data: &mut [u8], theme: &Theme, w: &DividerWidget) {
    draw_divider(data, w.x, w.y, w.w, theme);
}

fn draw_progress_widget(data: &mut [u8], theme: &Theme, w: &ProgressWidget, bindings: &rhai::Map) {
    let percent = binding_int(bindings, &w.bind).unwrap_or(0);
    draw_progress(data, w.x, w.y, w.w, w.h, percent, theme);
}

fn draw_analog_clock_widget(
    data: &mut [u8],
    theme: &Theme,
    w: &AnalogClockWidget,
    bindings: &rhai::Map,
) {
    let hour = binding_int(bindings, &w.hour_bind).unwrap_or(0);
    let minute = binding_int(bindings, &w.minute_bind).unwrap_or(0);
    let second = binding_int(bindings, &w.second_bind).unwrap_or(0);
    draw_analog_clock(data, w.cx, w.cy, w.r, hour, minute, second, theme);
}

fn resolve_token(theme: &Theme, token: &str) -> Option<u16> {
    theme.resolve(token)
}

fn resolve_widget_color(
    theme: &Theme,
    fixed: Option<&str>,
    bind_key: Option<&str>,
    bindings: &rhai::Map,
) -> Option<u16> {
    if let Some(key) = bind_key {
        if let Some(val) = bindings.get(key) {
            if let Some(s) = dynamic_to_string(val.clone()) {
                return theme.resolve(&s).or_else(|| parse_hex(&s));
            }
        }
    }
    fixed.and_then(|s| theme.resolve(s).or_else(|| parse_hex(s)))
}

fn binding_string(bindings: &rhai::Map, key: &str) -> String {
    bindings
        .get(key)
        .and_then(|v| dynamic_to_string(v.clone()))
        .unwrap_or_default()
}

fn binding_int(bindings: &rhai::Map, key: &str) -> Option<i32> {
    bindings.get(key).and_then(|v| v.clone().as_int().ok())
}

fn dynamic_to_string(val: Dynamic) -> Option<String> {
    if let Ok(s) = val.clone().into_string() {
        return Some(s);
    }
    if let Ok(i) = val.as_int() {
        return Some(i.to_string());
    }
    None
}
