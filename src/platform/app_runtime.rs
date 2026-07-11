//! Load and run a single app bundle (manifest + ui + Rhai).

use alloc::string::String;
use alloc::vec::Vec;

use esp_hal::time::Instant;
use rhai::{Engine, Map, Scope, AST};
use serde::Deserialize;

use crate::ui::descriptor::UiDescriptor;

use super::config::json_config_to_rhai;
use super::diag;
use super::embedded::{self, EmbeddedApp};
use super::rhai_bridge::{format_rhai_error, AppContext};

const RHAI_WRAPPER: &str = r#"
fn __esp_on_load(ctx) {
    on_load(ctx)
}

fn __esp_on_tick(ctx) {
    on_tick(ctx)
}
"#;

#[derive(Debug, Clone, Deserialize)]
pub struct AppManifest {
    pub id: String,
    pub version: String,
    pub name: String,
    pub refresh_sec: u32,
    #[serde(default)]
    pub apis: Vec<String>,
}

pub struct AppRuntime {
    pub manifest: AppManifest,
    pub ui: UiDescriptor,
    ctx: AppContext,
    ast: AST,
    scope: Scope<'static>,
    loaded: bool,
}

impl AppRuntime {
    pub fn from_embedded(
        engine: &Engine,
        app: &EmbeddedApp,
        screen_config: &serde_json::Map<String, serde_json::Value>,
    ) -> Result<Self, String> {
        log::info!("app {}: parsing manifest", app.id);
        let manifest: AppManifest = serde_json::from_str(app.manifest)
            .map_err(|e| alloc::format!("manifest parse: {e}"))?;
        log::info!("app {}: parsing UI", app.id);
        let ui = UiDescriptor::parse(app.ui).map_err(|e| alloc::format!("ui parse: {e}"))?;
        log::info!("app {}: preparing source", app.id);
        let source = alloc::format!("{}\n{RHAI_WRAPPER}", app.script);
        diag::log_heap("pre-app-compile");
        log::info!(
            "rhai compile {}: script {} B",
            manifest.id,
            app.script.len()
        );
        let t0 = Instant::now();
        let mut ast = engine
            .compile(source)
            .map_err(|e| alloc::format!("rhai compile: {e}"))?;
        ast.clear_source();
        log::info!(
            "rhai compile {} ok in {} ms",
            manifest.id,
            t0.elapsed().as_millis()
        );
        diag::log_heap("post-app-compile");
        let rhai_config = json_config_to_rhai(screen_config);
        let allowed_apis = manifest.apis.clone();

        Ok(Self {
            manifest,
            ui,
            ctx: AppContext::new(rhai_config, 0, 0, allowed_apis),
            ast,
            scope: Scope::new(),
            loaded: false,
        })
    }

    pub fn from_id(
        engine: &Engine,
        app_id: &str,
        screen_config: &serde_json::Map<String, serde_json::Value>,
    ) -> Result<Self, String> {
        let app = embedded::find_embedded(app_id)
            .ok_or_else(|| alloc::format!("unknown app: {app_id}"))?;
        Self::from_embedded(engine, app, screen_config)
    }

    pub fn on_load(
        &mut self,
        engine: &Engine,
        boot_secs: i32,
        time_secs: i32,
    ) -> Result<(), String> {
        self.ctx.reset_for_load(boot_secs, time_secs);
        log::info!("rhai on_load {}", self.manifest.id);
        let t0 = Instant::now();
        self.ctx = engine
            .call_fn(
                &mut self.scope,
                &self.ast,
                "__esp_on_load",
                (self.ctx.clone(),),
            )
            .map_err(format_rhai_error)?;
        log::info!(
            "rhai on_load {} ok in {} ms",
            self.manifest.id,
            t0.elapsed().as_millis()
        );
        self.loaded = true;
        Ok(())
    }

    pub fn on_tick(
        &mut self,
        engine: &Engine,
        boot_secs: i32,
        time_secs: i32,
    ) -> Result<(), String> {
        if !self.loaded {
            self.on_load(engine, boot_secs, time_secs)?;
        }
        self.ctx.boot_secs = boot_secs;
        self.ctx.elapsed_secs = time_secs;
        log::info!("rhai on_tick {}", self.manifest.id);
        let t0 = Instant::now();
        self.ctx = engine
            .call_fn(
                &mut self.scope,
                &self.ast,
                "__esp_on_tick",
                (self.ctx.clone(),),
            )
            .map_err(format_rhai_error)?;
        log::info!(
            "rhai on_tick {} ok in {} ms",
            self.manifest.id,
            t0.elapsed().as_millis()
        );
        Ok(())
    }

    pub fn bindings(&self) -> &Map {
        self.ctx.bindings()
    }
}
