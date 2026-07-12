//! Hub SSE event processors — protocol v1 (`event` field) with device side effects.

use alloc::string::{String, ToString};

use serde::Deserialize;
use serde_json::Value;

use crate::platform::config::DeviceConfig;
use crate::platform::config_apply;
use crate::ui::theme::Theme;

/// Dispatch one hub SSE payload (JSON string from `data:` line).
pub fn dispatch(data: &str) {
    if data.is_empty() {
        return;
    }

    let event = json_string(data, "event").unwrap_or_default();
    log::info!("hub: sse {}", event);
    match event.as_str() {
        "client_connect" => handle_client_connect(data),
        "admin_command" => handle_admin_command(data),
        _ => log::warn!("hub: unhandled event {}", data),
    }
}

fn handle_client_connect(data: &str) {
    let client_id = json_string(data, "client_id").unwrap_or_default();
    let session = json_u32(data, "session").unwrap_or(0);
    let replaced = json_bool(data, "replaced");
    let theme = json_string(data, "theme").unwrap_or_default();

    log::info!(
        "hub: client_connect id={} session={} replaced={}",
        client_id,
        session,
        replaced
    );

    if !theme.is_empty() {
        apply_change_theme(&theme);
    }
}

fn handle_admin_command(data: &str) {
    let envelope: AdminCommandEnvelope = match serde_json::from_str(data) {
        Ok(e) => e,
        Err(e) => {
            log::warn!(
                "hub: admin_command parse failed: {} ({} B)",
                e,
                data.len()
            );
            return;
        }
    };

    match envelope.command.as_str() {
        "change_theme" => {
            let theme = envelope
                .params
                .get("theme")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            if theme.is_empty() {
                log::warn!("hub: change_theme missing theme param");
                return;
            }
            apply_change_theme(theme);
        }
        "set_config" => {
            if !envelope.params.is_object() {
                log::warn!("hub: set_config params not an object");
                return;
            }
            let params_json = match serde_json::to_string(&envelope.params) {
                Ok(s) => s,
                Err(e) => {
                    log::warn!("hub: set_config serialize failed: {}", e);
                    return;
                }
            };
            let config = match DeviceConfig::parse(&params_json) {
                Ok(c) => c,
                Err(e) => {
                    log::warn!("hub: set_config invalid device config json: {}", e);
                    return;
                }
            };
            if let Err(e) = config.validate() {
                log::warn!("hub: set_config invalid: {}", e);
                return;
            }
            if let Some(theme) = &config.theme {
                apply_change_theme(theme);
            }
            log::info!("hub: set_config received ({} bytes)", params_json.len());
            config_apply::schedule(params_json);
        }
        other => log::warn!("hub: unknown admin command {}", other),
    }
}

#[derive(Deserialize)]
struct AdminCommandEnvelope {
    command: String,
    #[serde(default)]
    params: Value,
}

fn apply_change_theme(name: &str) {
    log::info!("hub: change_theme -> {}", name);
    Theme::set_global_theme(name);
    Theme::remember_preference(name);
}

fn json_string(json: &str, key: &str) -> Option<String> {
    let needle = alloc::format!("\"{key}\":\"");
    let start = json.find(&needle)? + needle.len();
    let rest = &json[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn json_u32(json: &str, key: &str) -> Option<u32> {
    let needle = alloc::format!("\"{key}\":");
    let start = json.find(&needle)? + needle.len();
    let rest = &json[start..];
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse().ok()
}

fn json_bool(json: &str, key: &str) -> bool {
    let needle = alloc::format!("\"{key}\":");
    let Some(start) = json.find(&needle) else {
        return false;
    };
    let rest = &json[start + needle.len()..];
    rest.starts_with("true")
}
