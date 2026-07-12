//! Sandboxed Rhai `ctx` API exposed to app scripts.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use rhai::{CustomType, Dynamic, Map, TypeBuilder};

use super::net::{http_get, hub_connected, hub_rpc, HttpResponse, RpcResponse};
use super::wall_clock;

/// Per-screen script context — bindings feed the UI renderer.
#[derive(Clone)]
pub struct AppContext {
    pub bindings: Map,
    pub config: Map,
    /// Seconds since local midnight when wall clock is synced.
    pub elapsed_secs: i32,
    /// Monotonic boot seconds (for time sync fallback).
    pub boot_secs: i32,
    allowed_apis: Vec<String>,
}

impl AppContext {
    pub fn new(config: Map, boot_secs: i32, time_secs: i32, allowed_apis: Vec<String>) -> Self {
        Self {
            bindings: Map::new(),
            config,
            elapsed_secs: time_secs,
            boot_secs,
            allowed_apis,
        }
    }

    pub fn bindings(&self) -> &Map {
        &self.bindings
    }

    pub fn reset_for_load(&mut self, boot_secs: i32, time_secs: i32) {
        self.bindings.clear();
        self.boot_secs = boot_secs;
        self.elapsed_secs = time_secs;
    }

    pub fn allows(&self, api: &str) -> bool {
        self.allowed_apis.iter().any(|a| a == api)
    }

    pub fn set(&mut self, key: &str, value: Dynamic) {
        self.bindings.insert(key.into(), value);
    }

    pub fn get(&mut self, key: &str) -> Dynamic {
        self.bindings.get(key).cloned().unwrap_or(Dynamic::UNIT)
    }

    pub fn config(&self, key: &str) -> Dynamic {
        self.config.get(key).cloned().unwrap_or(Dynamic::UNIT)
    }

    pub fn elapsed_secs(&self) -> i32 {
        self.elapsed_secs
    }

    pub fn time_synced(&self) -> bool {
        wall_clock::is_synced()
    }

    pub fn local_hour(&self) -> i32 {
        wall_clock::local_hms(self.boot_secs).0
    }

    pub fn local_minute(&self) -> i32 {
        wall_clock::local_hms(self.boot_secs).1
    }

    pub fn local_second(&self) -> i32 {
        wall_clock::local_hms(self.boot_secs).2
    }

    pub fn date_line(&self) -> String {
        wall_clock::date_line(self.boot_secs)
    }

    pub fn log(&self, msg: Dynamic) {
        if let Ok(s) = msg.clone().into_string() {
            log::info!("[app] {}", s);
        } else if let Ok(i) = msg.as_int() {
            log::info!("[app] {}", i);
        }
    }

    pub fn http_get(&self, url: &str) -> Map {
        if !self.allows("http.get") {
            return HttpResponse::err("http.get not allowed in manifest").to_rhai_map();
        }
        let resp = http_get(url);
        wall_clock::ingest_http_date(resp.date_unix);
        resp.to_rhai_map()
    }

    pub fn hub_connected(&self) -> bool {
        hub_connected()
    }

    /// RPC to LAN hub. `params_json` is a JSON object string, e.g. `"{}"` or `"{\"city\":\"bangalore\"}"`.
    /// `version` empty string → server default 0.0.1.
    pub fn rpc(&self, method: &str, version: &str, params_json: &str) -> Map {
        if !self.allows("hub.rpc") {
            return RpcResponse::err("hub.rpc not allowed in manifest").to_rhai_map();
        }
        let ver = if version.is_empty() { None } else { Some(version) };
        hub_rpc(method, ver, params_json).to_rhai_map()
    }
}

impl CustomType for AppContext {
    fn build(mut builder: TypeBuilder<Self>) {
        builder.with_name("ctx");
        builder.with_fn("set", |ctx: &mut Self, key: &str, value: Dynamic| {
            ctx.set(key, value);
        });
        builder.with_fn("get", |ctx: &mut Self, key: &str| ctx.get(key));
        builder.with_fn("config", |ctx: &mut Self, key: &str| ctx.config(key));
        builder.with_fn("elapsed_secs", |ctx: &mut Self| ctx.elapsed_secs());
        builder.with_fn("time_synced", |ctx: &mut Self| ctx.time_synced());
        builder.with_fn("local_hour", |ctx: &mut Self| ctx.local_hour());
        builder.with_fn("local_minute", |ctx: &mut Self| ctx.local_minute());
        builder.with_fn("local_second", |ctx: &mut Self| ctx.local_second());
        builder.with_fn("date_line", |ctx: &mut Self| ctx.date_line());
        builder.with_fn("log", |ctx: &mut Self, msg: Dynamic| ctx.log(msg));
        builder.with_fn("http_get", |ctx: &mut Self, url: &str| ctx.http_get(url));
        builder.with_fn("hub_connected", |ctx: &mut Self| ctx.hub_connected());
        builder.with_fn("rpc", |ctx: &mut Self, method: &str, version: &str, params_json: &str| {
            ctx.rpc(method, version, params_json)
        });
    }
}

pub fn make_engine() -> rhai::Engine {
    log::info!("rhai: Engine::new");
    let mut engine = rhai::Engine::new();
    log::info!("rhai: limits");
    engine.set_max_operations(20_000);
    engine.set_max_expr_depths(32, 32);
    log::info!("rhai: register parse_int");
    engine.register_fn("parse_int", |s: String| -> i32 {
        s.trim().parse().unwrap_or(0)
    });
    log::info!("rhai: build_type AppContext");
    engine.build_type::<AppContext>();
    log::info!("rhai: engine ready");
    engine
}

pub fn format_rhai_error(err: alloc::boxed::Box<rhai::EvalAltResult>) -> String {
    err.to_string()
}
