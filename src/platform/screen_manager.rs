//! Four independent screen instances — tick Rhai, render, blit.

use alloc::string::String;

use esp_hal::time::Instant;
use rhai::Engine;

use crate::drivers::frame::{FrameBuffer, FRAME_HEIGHT, FRAME_WIDTH, TILE_HEIGHT};
use crate::drivers::ili9225::{Ili9225, Rotation};
use crate::drivers::spi_dma::SpiDmaDisplay;
use crate::ui::renderer::Renderer;

use super::app_runtime::AppRuntime;
use super::config::{DeviceConfig, ScreenSlot};
use super::diag;
use super::embedded::DEVICE_JSON;
use super::rhai_bridge::make_engine;
use super::wall_clock;

const NUM_DISPLAYS: usize = 4;

type Display<'d, 'bus> = Ili9225<SpiDmaDisplay<'d, 'bus>>;

pub struct ScreenManager {
    engine: Engine,
    slots: [Option<ScreenInstance>; NUM_DISPLAYS],
    boot: Instant,
    timezone: alloc::string::String,
}

/// Rhai ASTs compiled before WiFi init; tiled rendering preserves enough
/// internal memory for both the engine and radio driver.
pub struct PrecompiledScreens {
    engine: Engine,
    slots: [Option<ScreenInstance>; NUM_DISPLAYS],
    boot: Instant,
    timezone: alloc::string::String,
}

impl PrecompiledScreens {
    pub fn from_device_json() -> Result<Self, String> {
        log::info!("screen manager: parsing device.json");
        let config = DeviceConfig::parse(DEVICE_JSON).map_err(|e| alloc::format!("config: {e}"))?;
        config.validate().map_err(|e| alloc::format!("{e}"))?;
        Self::from_config(&config)
    }

    pub fn from_config(config: &DeviceConfig) -> Result<Self, String> {
        let (slots, engine) = precompile_slots(config)?;
        Ok(Self {
            engine,
            slots,
            boot: Instant::now(),
            timezone: config.timezone.clone(),
        })
    }

    pub fn into_manager(self) -> ScreenManager {
        log::info!("screen manager: reusing shared compile engine");
        ScreenManager {
            engine: self.engine,
            slots: self.slots,
            boot: self.boot,
            timezone: self.timezone,
        }
    }
}

struct ScreenInstance {
    rotation: Rotation,
    app_id: String,
    screen_config: serde_json::Map<String, serde_json::Value>,
    runtime: Option<AppRuntime>,
    load_failed: bool,
    bootstrapped: bool,
    last_script_tick: i32,
    last_tick_ms: u64,
    dirty: bool,
    last_error: Option<String>,
}

impl ScreenManager {
    pub fn from_device_json() -> Result<Self, String> {
        Ok(PrecompiledScreens::from_device_json()?.into_manager())
    }

    pub fn from_config(config: &DeviceConfig) -> Result<Self, String> {
        Ok(PrecompiledScreens::from_config(config)?.into_manager())
    }

    /// Apply per-display rotation from `device.json` (call after `init_registers`).
    pub fn apply_rotations<'d, 'bus>(&self, displays: &mut [Display<'d, 'bus>; NUM_DISPLAYS]) {
        for (idx, slot) in self.slots.iter().enumerate() {
            if let Some(screen) = slot {
                displays[idx].set_rotation(screen.rotation);
                log::info!("Display {} rotation: {}", idx, screen.rotation.as_str());
            }
        }
    }

    /// Clear panels that have no app assigned (e.g. after provisioning left setup text).
    pub fn blank_inactive<'d, 'bus>(&mut self, displays: &mut [Display<'d, 'bus>; NUM_DISPLAYS]) {
        use crate::ui::font::pixels::fill_screen;
        use crate::ui::theme::Theme;

        for (idx, slot) in self.slots.iter().enumerate() {
            if slot.is_none() {
                for y in (0..FRAME_HEIGHT).step_by(TILE_HEIGHT) {
                    let rows = (FRAME_HEIGHT - y).min(TILE_HEIGHT);
                    crate::drivers::frame::with_ui_frame(|frame| {
                        fill_screen(&mut frame.data, Theme::DEFAULT.bg);
                        displays[idx].blit_rows(y as u16, &frame.data[..rows * FRAME_WIDTH * 2]);
                    });
                }
                log::info!("Display {} blanked (no app assigned)", idx);
            }
        }
    }

    pub fn is_bootstrapped(&self, display: usize) -> bool {
        self.slots
            .get(display)
            .and_then(|s| s.as_ref())
            .map(|s| s.bootstrapped)
            .unwrap_or(true)
    }

    pub fn all_bootstrapped(&self) -> bool {
        self.slots
            .iter()
            .all(|slot| slot.as_ref().map(|s| s.bootstrapped).unwrap_or(true))
    }

    /// Loader mask: `true` = still show WiFi loader on that panel.
    pub fn loader_mask(&self) -> [bool; NUM_DISPLAYS] {
        core::array::from_fn(|i| {
            self.slots[i]
                .as_ref()
                .map(|s| !s.bootstrapped)
                .unwrap_or(false)
        })
    }

    /// Repaint every active screen and schedule an immediate `on_tick`.
    pub fn finish_boot<'d, 'bus>(&mut self, displays: &mut [Display<'d, 'bus>; NUM_DISPLAYS]) {
        for slot in self.slots.iter_mut().flatten() {
            slot.dirty = true;
            slot.last_script_tick = -1;
            slot.last_tick_ms = 0;
        }
        self.repaint_all(displays);
    }

    pub fn repaint_all<'d, 'bus>(&mut self, displays: &mut [Display<'d, 'bus>; NUM_DISPLAYS]) {
        for (idx, slot) in self.slots.iter_mut().enumerate() {
            let Some(screen) = slot else {
                continue;
            };
            screen.dirty = true;
            crate::drivers::frame::with_ui_frame(|frame| {
                blit_screen(frame, displays, idx, screen);
            });
        }
    }

    pub fn run_loop<'d, 'bus>(&mut self, displays: &mut [Display<'d, 'bus>; NUM_DISPLAYS]) -> ! {
        loop {
            self.tick_once(displays);
        }
    }

    /// Paint the next screen's `on_load` frame (no `on_tick` / HTTP). Returns `true` if one was painted.
    pub fn boot_paint_one<'d, 'bus>(
        &mut self,
        displays: &mut [Display<'d, 'bus>; NUM_DISPLAYS],
    ) -> bool {
        let boot_secs = self.boot_secs();
        let boot_ms = self.boot.elapsed().as_millis();
        let time_secs = wall_clock::local_secs_of_day(boot_secs);

        let next = self.next_boot_index();
        let Some(idx) = next else {
            return false;
        };
        let app_id = self.slots[idx].as_ref().unwrap().app_id.clone();
        log::info!("boot: display {} loading app {}", idx, app_id);
        let slot = self.slots[idx].as_mut().unwrap();
        let screen = slot;
        if screen.bootstrapped {
            return false;
        }

        match screen.ensure_runtime(&self.engine) {
            Ok(()) => {
                match screen
                    .runtime
                    .as_mut()
                    .unwrap()
                    .on_load(&self.engine, boot_secs, time_secs)
                {
                    Ok(()) => {
                        screen.bootstrapped = true;
                        screen.last_script_tick = -1;
                        screen.last_tick_ms = 0;
                        screen.last_error = None;
                        screen.dirty = true;
                    }
                    Err(e) => {
                        log::error!("display {} on_load: {}", idx, e);
                        screen.bootstrapped = true;
                        screen.last_script_tick = -1;
                        screen.last_tick_ms = 0;
                        screen.last_error = Some(e);
                        screen.dirty = true;
                    }
                }
            }
            Err(e) => {
                log::error!("display {} load: {}", idx, e);
                screen.bootstrapped = true;
                screen.last_script_tick = -1;
                screen.last_tick_ms = 0;
                screen.last_error = Some(e);
                screen.dirty = true;
            }
        }

        if screen.dirty {
            log::info!("boot: display {} blit app {}", idx, app_id);
            crate::drivers::frame::with_ui_frame(|frame| {
                blit_screen(frame, displays, idx, screen);
            });
            return true;
        }

        false
    }

    /// Load lightweight apps before HTTP-heavy ones.
    fn next_boot_index(&self) -> Option<usize> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, slot)| {
                slot.as_ref()
                    .filter(|screen| !screen.bootstrapped)
                    .map(|screen| (i, boot_priority(&screen.app_id)))
            })
            .min_by_key(|(_, priority)| *priority)
            .map(|(i, _)| i)
    }

    /// One render cycle — also used from the async main loop alongside BLE/WiFi.
    pub fn tick_once<'d, 'bus>(&mut self, displays: &mut [Display<'d, 'bus>; NUM_DISPLAYS]) {
        wall_clock::maybe_sync_retry(&self.timezone, 15);

        let boot_secs = self.boot_secs();
        let boot_ms = self.boot.elapsed().as_millis();
        let time_secs = wall_clock::local_secs_of_day(boot_secs);

        for (idx, slot) in self.slots.iter_mut().enumerate() {
            let Some(screen) = slot else {
                continue;
            };

            if !screen.bootstrapped {
                continue;
            }

            if should_script_tick(screen, boot_ms) {
                screen.last_script_tick = boot_secs;
                screen.last_tick_ms = boot_ms;
                match screen.ensure_runtime(&self.engine) {
                    Ok(()) => match screen.runtime.as_mut().unwrap().on_tick(
                        &self.engine,
                        boot_secs,
                        time_secs,
                    ) {
                        Ok(()) => {
                            screen.last_error = None;
                            screen.dirty = true;
                        }
                        Err(e) => {
                            log::error!("display {}: {}", idx, e);
                            screen.last_error = Some(e);
                            screen.dirty = true;
                        }
                    },
                    Err(e) => {
                        log::error!("display {} load: {}", idx, e);
                        screen.last_error = Some(e);
                        screen.dirty = true;
                    }
                }
            }

            if screen.dirty {
                crate::drivers::frame::with_ui_frame(|frame| {
                    blit_screen(frame, displays, idx, screen);
                });
            }
        }
    }

    fn boot_secs(&self) -> i32 {
        self.boot.elapsed().as_secs() as i32
    }
}

fn blit_screen<'d, 'bus>(
    frame: &mut FrameBuffer,
    displays: &mut [Display<'d, 'bus>; NUM_DISPLAYS],
    idx: usize,
    screen: &mut ScreenInstance,
) {
    for y in (0..FRAME_HEIGHT).step_by(TILE_HEIGHT) {
        let rows = (FRAME_HEIGHT - y).min(TILE_HEIGHT);
        crate::ui::font::pixels::set_viewport_y(y as i32);
        if let Some(err) = &screen.last_error {
            Renderer::draw_error(frame, "App error", err);
        } else if let Some(runtime) = &screen.runtime {
            Renderer::draw(frame, &runtime.ui, runtime.bindings());
        } else {
            Renderer::draw_error(frame, "Loading", &screen.app_id);
        }
        displays[idx].blit_rows(y as u16, &frame.data[..rows * FRAME_WIDTH * 2]);
    }
    crate::ui::font::pixels::set_viewport_y(0);
    screen.dirty = false;
}

impl ScreenInstance {
    fn new_deferred(slot: &ScreenSlot) -> Self {
        Self {
            rotation: slot.rotation(),
            app_id: slot.app.clone(),
            screen_config: slot.config.clone(),
            runtime: None,
            load_failed: false,
            bootstrapped: false,
            last_script_tick: -1,
            last_tick_ms: 0,
            dirty: true,
            last_error: None,
        }
    }

    fn ensure_runtime(&mut self, engine: &Engine) -> Result<(), String> {
        if self.runtime.is_some() {
            return Ok(());
        }
        if self.load_failed {
            return Err(self
                .last_error
                .clone()
                .unwrap_or_else(|| String::from("app load failed")));
        }
        log::info!("loading app {}", self.app_id);
        match AppRuntime::from_id(engine, &self.app_id, &self.screen_config) {
            Ok(runtime) => {
                self.runtime = Some(runtime);
                Ok(())
            }
            Err(e) => {
                self.load_failed = true;
                self.last_error = Some(e.clone());
                Err(e)
            }
        }
    }

    fn refresh_interval_ms(&self) -> u32 {
        self.runtime
            .as_ref()
            .map(|r| r.manifest.refresh_sec.max(1) * 1000)
            .unwrap_or(1000)
    }
}

fn should_script_tick(screen: &ScreenInstance, boot_ms: u64) -> bool {
    let interval = screen.refresh_interval_ms() as u64;
    if screen.last_tick_ms == 0 {
        return true;
    }
    boot_ms.saturating_sub(screen.last_tick_ms) >= interval
}

fn boot_priority(app_id: &str) -> u8 {
    match app_id {
        "clock" => 0,
        "analog-clock" => 1,
        "weather-bangalore" => 3,
        _ => 2,
    }
}

/// Compile largest / HTTP-heavy apps first while internal DRAM is still free.
fn compile_priority(app_id: &str) -> u8 {
    match app_id {
        "weather-bangalore" => 0,
        "analog-clock" => 1,
        "clock" => 2,
        _ => 3,
    }
}

fn precompile_slots(
    config: &DeviceConfig,
) -> Result<([Option<ScreenInstance>; NUM_DISPLAYS], Engine), String> {
    let mut slots: [Option<ScreenInstance>; NUM_DISPLAYS] = [None, None, None, None];

    for slot in &config.screens {
        if !slot.enabled {
            log::info!("Display {} disabled in device.json", slot.display);
            continue;
        }
        let instance = ScreenInstance::new_deferred(slot);
        if slots[slot.display].is_some() {
            return Err(alloc::format!("duplicate display index {}", slot.display));
        }
        slots[slot.display] = Some(instance);
    }

    let mut pending: alloc::vec::Vec<usize> = slots
        .iter()
        .enumerate()
        .filter_map(|(i, s)| s.as_ref().map(|_| i))
        .collect();
    pending.sort_by_key(|&i| compile_priority(&slots[i].as_ref().unwrap().app_id));

    log::info!("screen manager: rhai compile");
    diag::log_heap("pre-compile");

    // Rhai stays internal. The renderer uses a small reusable tile instead of
    // a 75 KiB full-screen buffer to preserve the WiFi reserve.
    let engine = make_engine();
    let mut compiled_count = 0;
    for &idx in &pending {
        let result = {
            let screen = slots[idx].as_ref().unwrap();
            log::info!("pre-compile app {} (display {})", screen.app_id, idx);
            AppRuntime::from_id(&engine, &screen.app_id, &screen.screen_config)
        };
        match result {
            Ok(runtime) => {
                compiled_count += 1;
                slots[idx].as_mut().unwrap().runtime = Some(runtime);
            }
            Err(e) => {
                let app_id = &slots[idx].as_ref().unwrap().app_id;
                log::error!("pre-compile {} failed: {}", app_id, e);
                if let Some(slot) = slots[idx].as_mut() {
                    slot.load_failed = true;
                    slot.last_error = Some(e);
                }
            }
        }
    }

    log::info!("screen manager: {} apps pre-compiled", compiled_count);
    Ok((slots, engine))
}
