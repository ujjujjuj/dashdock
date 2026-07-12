//! Host-side Rhai compile + dry-run check for espdisplay app bundles.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use rhai::{CustomType, Dynamic, Engine, Map, Scope, TypeBuilder};

/// Must stay in sync with `src/platform/app_runtime.rs`.
const RHAI_WRAPPER: &str = r#"
fn __esp_on_load(ctx) {
    on_load(ctx)
}

fn __esp_on_tick(ctx) {
    on_tick(ctx)
}
"#;

const SAMPLE_WTTR_BODY: &str = "Bangalore|Partly cloudy| +25°C|Feels +27°C|79%|→19km/h";

fn main() -> ExitCode {
    let repo_root = env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .canonicalize()
                .expect("repo root")
        });

    let apps_dir = repo_root.join("apps");
    if !apps_dir.is_dir() {
        eprintln!("rhai-lint: apps dir not found: {}", apps_dir.display());
        return ExitCode::from(2);
    }

    let engine = make_engine();
    let scripts = collect_scripts(&apps_dir);
    if scripts.is_empty() {
        eprintln!("rhai-lint: no app.rhai files under {}", apps_dir.display());
        return ExitCode::from(2);
    }

    let mut failed = 0usize;
    for path in &scripts {
        let app_id = path
            .parent()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.display().to_string());

        let manifest_path = path.parent().unwrap().join("manifest.json");
        let apis = read_http_apis(&manifest_path);

        match lint_script(&engine, path, &apis) {
            Ok(()) => println!("ok  {app_id}"),
            Err(msg) => {
                eprintln!("FAIL {app_id}");
                eprintln!("  file: {}", path.display());
                eprintln!("  {msg}");
                failed += 1;
            }
        }
    }

    if failed > 0 {
        eprintln!("\nrhai-lint: {failed} script(s) failed");
        ExitCode::from(1)
    } else {
        println!("\nrhai-lint: {} script(s) ok", scripts.len());
        ExitCode::from(0)
    }
}

fn collect_scripts(apps_dir: &Path) -> Vec<PathBuf> {
    let mut scripts = Vec::new();
    let entries = fs::read_dir(apps_dir).expect("read apps dir");
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let script = path.join("app.rhai");
        if script.is_file() {
            scripts.push(script);
        }
    }
    scripts.sort();
    scripts
}

fn read_http_apis(manifest_path: &Path) -> Vec<String> {
    let Ok(raw) = fs::read_to_string(manifest_path) else {
        return Vec::new();
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return Vec::new();
    };
    json.get("apis")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Clone)]
struct MockCtx {
    bindings: Map,
    config: Map,
    elapsed_secs: i32,
    boot_secs: i32,
    allowed_apis: Vec<String>,
}

impl MockCtx {
    fn new(allowed_apis: Vec<String>) -> Self {
        Self {
            bindings: Map::new(),
            config: Map::new(),
            elapsed_secs: 0,
            boot_secs: 0,
            allowed_apis,
        }
    }

    fn allows(&self, api: &str) -> bool {
        self.allowed_apis.iter().any(|a| a == api)
    }

    fn set(&mut self, key: &str, value: Dynamic) {
        self.bindings.insert(key.into(), value);
    }

    fn get(&mut self, key: &str) -> Dynamic {
        self.bindings
            .get(key)
            .cloned()
            .unwrap_or(Dynamic::UNIT)
    }

    fn config(&self, key: &str) -> Dynamic {
        self.config
            .get(key)
            .cloned()
            .unwrap_or(Dynamic::UNIT)
    }

    fn http_get(&self, _url: &str) -> Map {
        let mut map = Map::new();
        map.insert("status".into(), Dynamic::from(200));
        map.insert("body".into(), Dynamic::from(SAMPLE_WTTR_BODY));
        map
    }

    fn hub_connected(&self) -> bool {
        true
    }

    fn rpc(&self, method: &str, _version: &str, _params_json: &str) -> Map {
        let mut map = Map::new();
        map.insert("ok".into(), Dynamic::from(true));
        map.insert(
            "body".into(),
            Dynamic::from(format!("{{\"method\":\"{method}\"}}")),
        );
        map
    }

    fn time_synced(&self) -> bool {
        true
    }

    fn local_hour(&self) -> i32 {
        23
    }

    fn local_minute(&self) -> i32 {
        30
    }

    fn local_second(&self) -> i32 {
        0
    }

    fn date_line(&self) -> String {
        String::from("Sat 11 Jul 2026")
    }
}

impl CustomType for MockCtx {
    fn build(mut builder: TypeBuilder<Self>) {
        builder.with_name("ctx");
        builder.with_fn("set", |ctx: &mut Self, key: &str, value: Dynamic| {
            ctx.set(key, value);
        });
        builder.with_fn("get", |ctx: &mut Self, key: &str| ctx.get(key));
        builder.with_fn("config", |ctx: &mut Self, key: &str| ctx.config(key));
        builder.with_fn("elapsed_secs", |ctx: &mut Self| ctx.elapsed_secs);
        builder.with_fn("time_synced", |ctx: &mut Self| ctx.time_synced());
        builder.with_fn("local_hour", |ctx: &mut Self| ctx.local_hour());
        builder.with_fn("local_minute", |ctx: &mut Self| ctx.local_minute());
        builder.with_fn("local_second", |ctx: &mut Self| ctx.local_second());
        builder.with_fn("date_line", |ctx: &mut Self| ctx.date_line());
        builder.with_fn("log", |_ctx: &mut Self, _msg: Dynamic| {});
        builder.with_fn("http_get", |ctx: &mut Self, url: &str| {
            if !ctx.allows("http.get") {
                let mut map = Map::new();
                map.insert(
                    "error".into(),
                    Dynamic::from("http.get not allowed in manifest"),
                );
                return map;
            }
            ctx.http_get(url)
        });
        builder.with_fn("hub_connected", |ctx: &mut Self| ctx.hub_connected());
        builder.with_fn("rpc", |ctx: &mut Self, method: &str, version: &str, params_json: &str| {
            if !ctx.allows("hub.rpc") {
                let mut map = Map::new();
                map.insert(
                    "error".into(),
                    Dynamic::from("hub.rpc not allowed in manifest"),
                );
                return map;
            }
            ctx.rpc(method, version, params_json)
        });
    }
}

fn make_engine() -> Engine {
    let mut engine = Engine::new();
    engine.set_max_operations(20_000);
    engine.set_max_expr_depths(32, 32);
    engine.register_fn("parse_int", |s: String| -> i32 {
        s.trim().parse().unwrap_or(0)
    });
    engine.build_type::<MockCtx>();
    engine
}

fn lint_script(engine: &Engine, path: &Path, apis: &[String]) -> Result<(), String> {
    let script = fs::read_to_string(path).map_err(|e| format!("read: {e}"))?;
    let source = format!("{script}\n{RHAI_WRAPPER}");
    let ast = engine
        .compile(source)
        .map_err(|e| format!("compile: {e}"))?;

    let mut scope = Scope::new();
    let ctx = MockCtx::new(apis.to_vec());

    let _: MockCtx = engine
        .call_fn(&mut scope, &ast, "__esp_on_load", (ctx.clone(),))
        .map_err(|e| format!("on_load: {e}"))?;

    let _: MockCtx = engine
        .call_fn(&mut scope, &ast, "__esp_on_tick", (ctx,))
        .map_err(|e| format!("on_tick: {e}"))?;

    Ok(())
}
