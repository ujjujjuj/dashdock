//! `ui.json` layout descriptor.

use alloc::string::String;
use alloc::vec::Vec;

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct UiDescriptor {
    #[serde(default = "default_theme")]
    pub theme: String,
    pub background: String,
    pub widgets: Vec<Widget>,
}

fn default_theme() -> String {
    String::from("hearth")
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Widget {
    Text(TextWidget),
    Rect(RectWidget),
    Panel(PanelWidget),
    Divider(DividerWidget),
    Progress(ProgressWidget),
    AnalogClock(AnalogClockWidget),
}

#[derive(Debug, Clone, Deserialize)]
pub struct TextWidget {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub font: String,
    pub bind: String,
    #[serde(default)]
    pub w: Option<u32>,
    /// Max height in pixels; text wraps and clips inside the box (default: to screen bottom).
    #[serde(default)]
    pub max_h: Option<u32>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub color_bind: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RectWidget {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub color_bind: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PanelWidget {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    #[serde(default = "default_true")]
    pub accent_edge: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DividerWidget {
    pub x: i32,
    pub y: i32,
    pub w: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProgressWidget {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub bind: String,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub track: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AnalogClockWidget {
    pub cx: i32,
    pub cy: i32,
    pub r: i32,
    pub hour_bind: String,
    pub minute_bind: String,
    pub second_bind: String,
}

fn default_true() -> bool {
    true
}

impl UiDescriptor {
    pub fn parse(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }
}
