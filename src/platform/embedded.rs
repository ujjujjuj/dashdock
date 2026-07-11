//! Embedded app bundles until LittleFS is wired (Phase 2).

pub const DEVICE_JSON: &str = include_str!("../../apps/device.json");

pub struct EmbeddedApp {
    pub id: &'static str,
    pub manifest: &'static str,
    pub ui: &'static str,
    pub script: &'static str,
}

pub static CLOCK: EmbeddedApp = EmbeddedApp {
    id: "clock",
    manifest: include_str!("../../apps/clock/manifest.json"),
    ui: include_str!("../../apps/clock/ui.json"),
    script: include_str!("../../apps/clock/app.rhai"),
};

pub static ANALOG_CLOCK: EmbeddedApp = EmbeddedApp {
    id: "analog-clock",
    manifest: include_str!("../../apps/analog-clock/manifest.json"),
    ui: include_str!("../../apps/analog-clock/ui.json"),
    script: include_str!("../../apps/analog-clock/app.rhai"),
};

pub static HTTP_DEMO: EmbeddedApp = EmbeddedApp {
    id: "http-demo",
    manifest: include_str!("../../apps/http-demo/manifest.json"),
    ui: include_str!("../../apps/http-demo/ui.json"),
    script: include_str!("../../apps/http-demo/app.rhai"),
};

pub static WEATHER_BANGALORE: EmbeddedApp = EmbeddedApp {
    id: "weather-bangalore",
    manifest: include_str!("../../apps/weather-bangalore/manifest.json"),
    ui: include_str!("../../apps/weather-bangalore/ui.json"),
    script: include_str!("../../apps/weather-bangalore/app.rhai"),
};

static APPS: &[&EmbeddedApp] = &[
    &CLOCK,
    &ANALOG_CLOCK,
    &HTTP_DEMO,
    &WEATHER_BANGALORE,
];

pub fn find_embedded(id: &str) -> Option<&'static EmbeddedApp> {
    APPS.iter().find(|a| a.id == id).copied()
}
