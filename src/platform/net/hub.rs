//! Persistent SSE link + versioned RPC client for the LAN hub server.

use alloc::string::{String, ToString};

use core::cell::RefCell;

use critical_section::Mutex;
use esp_hal::time::{Duration, Instant};
use heapless::Vec as HVec;

use super::hub_events;
use super::stack::{
    http_post, hub_connect, hub_disconnect, hub_is_connected, hub_recv,
    hub_socket_open, is_active, HttpResponse,
};
use crate::platform::storage::device_id;

/// Default hub host — same WiFi LAN as dev machine.
pub const HUB_HOST: &str = "192.168.1.2";
pub const HUB_PORT: u16 = 3847;

const SSE_BUF_MAX: usize = 4096;
const INITIAL_RECONNECT_DELAY: Duration = Duration::from_secs(1);
const MAX_RECONNECT_DELAY: Duration = Duration::from_secs(60);

static SSE_BUF: Mutex<RefCell<HVec<u8, SSE_BUF_MAX>>> =
    Mutex::new(RefCell::new(HVec::new()));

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
    next_connect: Option<Instant>,
    connecting: bool,
    /// Delay before the next reconnect attempt (doubles on failure, max 60s).
    retry_delay: Duration,
}

static HUB: Mutex<RefCell<HubState>> = Mutex::new(RefCell::new(HubState {
    next_connect: None,
    connecting: false,
    retry_delay: INITIAL_RECONNECT_DELAY,
}));

pub fn init() {
    critical_section::with(|cs| {
        let mut hub = HUB.borrow_ref_mut(cs);
        hub.next_connect = Some(Instant::now());
        hub.connecting = false;
        hub.retry_delay = INITIAL_RECONNECT_DELAY;
    });
    critical_section::with(|cs| {
        SSE_BUF.borrow_ref_mut(cs).clear();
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
            let due = hub.next_connect.map(|t| now >= t).unwrap_or(false);
            if hub.connecting || !due {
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
                if hub_is_connected() {
                    reset_retry(&mut hub);
                } else {
                    schedule_retry(now, &mut hub);
                }
            });
        }
        return;
    }

    if !hub_socket_open() {
        log::warn!("hub: SSE socket closed");
        force_reconnect(now);
        return;
    }

    let mut chunk = [0u8; 256];
    let n = hub_recv(&mut chunk);
    if n == 0 {
        return;
    }

    critical_section::with(|cs| {
        let mut buf = SSE_BUF.borrow_ref_mut(cs);
        let new_len = buf.len() + n;
        if new_len > SSE_BUF_MAX {
            let drop_len = new_len - SSE_BUF_MAX;
            if drop_len < buf.len() {
                buf.drain(..drop_len);
            } else {
                buf.clear();
            }
        }
        let _ = buf.extend_from_slice(&chunk[..n]);
        drain_sse_events(&mut buf);
    });
}

pub fn rpc(method: &str, version: Option<&str>, params_json: &str) -> RpcResponse {
    let client_id = match device_id::get() {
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
    let client_id = match device_id::get() {
        Some(id) => id,
        None => {
            log::warn!("hub: no device id");
            return;
        }
    };
    let path = alloc::format!("/hub/events?client_id={client_id}");
    match hub_connect(HUB_HOST, HUB_PORT, &path) {
        Ok(()) => {
            critical_section::with(|cs| SSE_BUF.borrow_ref_mut(cs).clear());
            log::info!("hub: SSE connected as {}", client_id);
        }
        Err(e) => log::warn!("hub: SSE connect failed: {}", e),
    }
}

fn reset_retry(hub: &mut HubState) {
    hub.retry_delay = INITIAL_RECONNECT_DELAY;
    hub.next_connect = None;
}

fn force_reconnect(now: Instant) {
    hub_disconnect();
    critical_section::with(|cs| {
        SSE_BUF.borrow_ref_mut(cs).clear();
        schedule_retry(now, &mut HUB.borrow_ref_mut(cs));
    });
}

fn schedule_retry(now: Instant, hub: &mut HubState) {
    let delay = hub.retry_delay;
    hub.next_connect = Some(now + delay);
    let next_secs = delay
        .as_secs()
        .saturating_mul(2)
        .min(MAX_RECONNECT_DELAY.as_secs());
    hub.retry_delay = Duration::from_secs(next_secs);
    log::info!(
        "hub: reconnect in {}s (next backoff {}s)",
        delay.as_secs(),
        hub.retry_delay.as_secs()
    );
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

fn drain_sse_events(buf: &mut HVec<u8, SSE_BUF_MAX>) {
    loop {
        let slice = buf.as_slice();
        let Some((pos, delim_len)) = find_sse_frame_end(slice) else {
            break;
        };
        let end = pos + delim_len;
        if let Ok(text) = core::str::from_utf8(&slice[..pos]) {
            for line in text.lines() {
                let line = line.trim_end_matches('\r');
                if let Some(data) = line.strip_prefix("data: ") {
                    handle_sse_data(data.trim());
                }
            }
        }
        let tail_len = slice.len() - end;
        if tail_len == 0 {
            buf.clear();
            break;
        }
        let mut tail = [0u8; SSE_BUF_MAX];
        tail[..tail_len].copy_from_slice(&slice[end..]);
        buf.clear();
        let _ = buf.extend_from_slice(&tail[..tail_len]);
    }
}

/// Hono/Bun SSE uses `\r\n\r\n` between events; tolerate bare `\n\n` too.
fn find_sse_frame_end(slice: &[u8]) -> Option<(usize, usize)> {
    if let Some(pos) = slice.windows(4).position(|w| w == b"\r\n\r\n") {
        return Some((pos, 4));
    }
    slice
        .windows(2)
        .position(|w| w == b"\n\n")
        .map(|pos| (pos, 2))
}

fn handle_sse_data(data: &str) {
    hub_events::dispatch(data);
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
