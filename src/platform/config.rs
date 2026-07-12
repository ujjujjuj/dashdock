//! `device.json` — which app runs on each display.

use alloc::string::String;
use alloc::vec::Vec;

use alloc::string::ToString;

use rhai::{Dynamic, Map};
use serde::Deserialize;
use serde_json::Value;

use crate::drivers::ili9225::Rotation;

#[derive(Debug, Clone, Deserialize)]
pub struct DeviceConfig {
    #[serde(default = "default_timezone")]
    pub timezone: String,
    /// Hub-managed global theme override (optional in embedded `device.json`).
    #[serde(default)]
    pub theme: Option<String>,
    #[serde(default)]
    pub screens: Vec<ScreenSlot>,
}

fn default_timezone() -> String {
    String::from("Asia/Kolkata")
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScreenSlot {
    pub display: usize,
    pub app: String,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default = "default_rotation")]
    pub rotation: String,
    #[serde(default)]
    pub config: serde_json::Map<String, Value>,
}

fn default_enabled() -> bool {
    true
}

fn default_rotation() -> String {
    String::from("portrait")
}

impl ScreenSlot {
    pub fn rotation(&self) -> Rotation {
        Rotation::parse(&self.rotation)
    }
}

impl DeviceConfig {
    pub fn parse(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        for slot in &self.screens {
            if slot.display >= 4 {
                return Err("device.json: display index must be 0–3");
            }
            if slot.enabled && slot.app.is_empty() {
                return Err("device.json: app id must not be empty");
            }
        }
        Ok(())
    }

    /// Boot / embedded config must list at least one screen.
    pub fn validate_boot(&self) -> Result<(), &'static str> {
        if self.screens.is_empty() {
            return Err("device.json: screens array is empty");
        }
        self.validate()
    }
}

pub fn json_config_to_rhai(map: &serde_json::Map<String, Value>) -> Map {
    let mut out = Map::new();
    for (k, v) in map {
        if let Some(d) = json_value_to_dynamic(v) {
            out.insert(k.clone().into(), d);
        }
    }
    out
}

fn json_value_to_dynamic(value: &Value) -> Option<Dynamic> {
    match value {
        Value::Null => None,
        Value::Bool(b) => Some(Dynamic::from(*b)),
        Value::Number(n) => n.as_i64().map(Dynamic::from),
        Value::String(s) => Some(Dynamic::from(s.as_str().to_string())),
        _ => None,
    }
}
