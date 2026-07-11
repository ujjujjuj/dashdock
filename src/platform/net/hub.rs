//! Persistent SSE link + versioned RPC client for the LAN hub server.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use core::cell::RefCell;

use critical_section::Mutex;
use esp_hal::time::{Duration, Instant};

use crate::ui::theme;

use super::stack::{
    device_id, http_post, hub_connect, hub_disconnect, hub_is_connected, hub_recv, is_active,
    HttpResponse,
};

/// Default hub host — same WiFi LAN as dev machine.
pub const HUB_HOST: &str = "192.168.1.2";
pub const HUB_PORT: u16 = 3847;

const SSE_BUF_MAX: usize = 2048;
const RECONNECT_DELAY: Duration = Duration::from_secs(5);

static SSE_BUF: Mutex<RefCell<Vec<u8>>> = Mutex::new(RefCell::new(Vec::new()));

#[derive(Clone, Debug)]
pub struct RpcResponse {
    pub ok: bool,
    pub body: String,
    pub error: String,
}

impl RpcResponse {
    pub fn err(message: &str) -> Self {
        Self {
            ok: false,
            body: String::new(),
            error: String::from(message),
        }
    }

    pub fn to_rhai_map(&self) -> rhai::Map {
        let mut map = rhai::Map::new();
        map.insert("ok".into(), rhai::Dynamic::from(self.ok));
        map.insert("body".into(), rhai::Dynamic::from(self.body.clone()));
        if !self.error.is_empty() {
            map.insert("error".into(), rhai::Dynamic::from(self.error.clone()));
        }
        map
    }
}

struct HubState {
    next_connect: Instant,
    connecting: bool,
}

static HUB: Mutex<RefCell<HubState>> = Mutex::new(RefCell::new(HubState {
    next_connect: Instant::MIN,
    connecting: false,
}));

pub fn init() {
    critical_section::with(|cs| {
        let mut hub = HUB.borrow_ref_mut(cs);
        hub.next_connect = Instant::now();
        hub.connecting = false;
    });
    critical_section::with(|cs| {
        if SSE_BUF.borrow_ref(cs).capacity() == 0 {
            *SSE_BUF.borrow_ref_mut(cs) = Vec::with_capacity(SSE_BUF_MAX);
        }
    });
    log::info!("hub: client init ({}:{})", HUB_HOST, HUB_PORT);
}

pub fn connected() -> bool {
    hub_is_connected()
}

pub fn poll() {
    if !is_active() {
        return;
    }

    let now = Instant::now();
    if !hub_is_connected() {
        let should_try = critical_section::with(|cs| {
            let mut hub = HUB.borrow_ref_mut(cs);
            if hub.connecting || now < hub.next_connect {
                return false;
            }
            hub.connecting = true;
            true
        });
        if should_try {
            try_connect();
            critical_section::with(|cs| {
                let mut hub = HUB.borrow_ref_mut(cs);
                hub.connecting = false;
                if !hub_is_connected() {
                    hub.next_connect = now + RECONNECT_DELAY;
                }
            });
        }
        return;
    }

    let mut chunk = [0u8; 256];
    let n = hub_recv(&mut chunk);
    if n == 0 {
        if !hub_is_connected() {
            log::warn!("hub: SSE disconnected");
            critical_section::with(|cs| {
                HUB.borrow_ref_mut(cs).next_connect = now + RECONNECT_DELAY;
            });
        }
        return;
    }

    critical_section::with(|cs| {
        let mut buf = SSE_BUF.borrow_ref_mut(cs);
        if buf.len() + n > SSE_BUF_MAX {
            let drop_len = buf.len() + n - SSE_BUF_MAX;
            if drop_len < buf.len() {
                buf.drain(..drop_len);
            } else {
                buf.clear();
            }
        }
        buf.extend_from_slice(&chunk[..n]);
        drain_sse_events(&mut buf);
    });
}

pub fn rpc(method: &str, version: Option<&str>, params_json: &str) -> RpcResponse {
    let client_id = match device_id() {
        Some(id) => id,
        None => return RpcResponse::err("device id unavailable"),
    };

    let version_field = match version {
        Some(v) if !v.is_empty() => alloc::format!(",\"version\":\"{v}\""),
        _ => String::new(),
    };

    let body = alloc::format!(
        "{{\"method\":\"{method}\",\"client_id\":\"{client_id}\"{version_field},\"params\":{params_json}}}"
    );
    let url = alloc::format!("http://{HUB_HOST}:{HUB_PORT}/hub/rpc");
    let resp = http_post(&url, &body);
    parse_rpc_http(resp)
}

fn try_connect() {
    let client_id = match device_id() {
        Some(id) => id,
        None => {
            log::warn!("hub: no device id");
            return;
        }
    };
    let path = alloc::format!("/hub/events?client_id={client_id}");
    match hub_connect(HUB_HOST, HUB_PORT, &path) {
        Ok(()) => log::info!("hub: SSE connected as {}", client_id),
        Err(e) => log::warn!("hub: SSE connect failed: {}", e),
    }
}

fn parse_rpc_http(resp: HttpResponse) -> RpcResponse {
    if !resp.error.is_empty() {
        return RpcResponse::err(&resp.error);
    }
    if resp.status != 200 {
        return RpcResponse::err(alloc::format!("http {}", resp.status).as_str());
    }
    let ok = json_bool(&resp.body, "ok").unwrap_or(false);
    if !ok {
        let err = json_string(&resp.body, "error").unwrap_or_else(|| "rpc failed".to_string());
        return RpcResponse::err(&err);
    }
    let result = json_raw(&resp.body, "result").unwrap_or_else(|| "null".to_string());
    RpcResponse {
        ok: true,
        body: result,
        error: String::new(),
    }
}

fn drain_sse_events(buf: &mut Vec<u8>) {
    while let Some(pos) = buf.windows(2).position(|w| w == b"\n\n") {
        let frame = buf.drain(..pos + 2).collect::<Vec<_>>();
        if let Ok(text) = core::str::from_utf8(&frame) {
            for line in text.lines() {
                if let Some(data) = line.strip_prefix("data: ") {
                    handle_sse_data(data.trim());
                }
            }
        }
    }
}

fn handle_sse_data(data: &str) {
    if data.is_empty() {
        return;
    }
    let event_type = json_string(data, "type").unwrap_or_default();
    match event_type.as_str() {
        "theme" => {
            if let Some(name) = json_string(data, "theme") {
                log::info!("hub: theme -> {}", name);
                theme::set_global_theme(&name);
            }
        }
        "connected" => log::info!("hub: SSE ready"),
        _ => log::debug!("hub: event {}", data),
    }
}

fn json_string(json: &str, key: &str) -> Option<String> {
    let needle = alloc::format!("\"{key}\":\"");
    let start = json.find(&needle)? + needle.len();
    let rest = &json[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn json_bool(json: &str, key: &str) -> Option<bool> {
    if json.contains(&alloc::format!("\"{key}\":true")) {
        Some(true)
    } else if json.contains(&alloc::format!("\"{key}\":false")) {
        Some(false)
    } else {
        None
    }
}

fn json_raw(json: &str, key: &str) -> Option<String> {
    let needle = alloc::format!("\"{key}\":");
    let start = json.find(&needle)? + needle.len();
    let rest = json[start..].trim_start();
    if rest.starts_with('"') {
        return json_string(json, key);
    }
    let end = rest
        .find(|c: char| c == ',' || c == '}')
        .unwrap_or(rest.len());
    Some(rest[..end].trim().to_string())
}
