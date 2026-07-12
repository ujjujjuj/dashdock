//! ESP32-S3 – 4× ILI9225 app platform with BLE WiFi provisioning.

#![no_std]
#![no_main]
#![feature(asm_experimental_arch)]

esp_bootloader_esp_idf::esp_app_desc!();

extern crate alloc;

use alloc::string::String;

mod drivers;
mod platform;
mod ui;

use embassy_executor::Spawner;
use embassy_futures::join::join;
use embassy_time::Timer;
use static_cell::StaticCell;

use drivers::frame;
use drivers::ili9225::Ili9225;
use drivers::spi_dma::{SharedSpiBus, SpiDmaDisplay};
use platform::alloc_policy;
use platform::ble::run_ble_provisioning;
use platform::diag;
use platform::net::slot;
use platform::net::{
    activate, hub_init, init_disconnect_tracking, init_net_state, net_state_mut, poll_hub,
    poll_stack, prepare_for_ble, provisioning_worker, try_connect_sta, ConnectOutcome,
};
use platform::config::DeviceConfig;
use platform::embedded::DEVICE_JSON;
use platform::screen_manager::{PrecompiledScreens, ScreenManager};
use platform::setup_screen::{self, WifiBootPhase};
use platform::storage::device_config as cached_config;
use platform::storage::device_id;
use platform::storage::slot as flash_slot;
use platform::storage::wifi_creds;

use esp_alloc as _;
use esp_backtrace as _;
use esp_hal::{
    clock::CpuClock,
    delay::Delay,
    gpio::{Level, Output, OutputConfig, Pull},
    rng::Rng,
    spi::{
        master::{Config, Spi},
        Mode,
    },
    time::Rate,
    timer::timg::TimerGroup,
};
use esp_radio::ble::controller::BleConnector;
use trouble_host::prelude::*;

const SPI_MHZ: u32 = 60;
const NUM_DISPLAYS: usize = 4;

static RADIO: StaticCell<esp_radio::Controller<'static>> = StaticCell::new();

enum BootMode {
    Apps {
        loader: setup_screen::WifiBootLoader,
    },
    Provision {
        clear_creds: bool,
    },
}

fn poll_wifi() {
    let _ = slot::with_wifi(|wifi| {
        net_state_mut(|state| wifi.poll(state));
    });
}

fn resolve_boot_config(cached: Option<String>) -> String {
    if let Some(json) = cached {
        match DeviceConfig::parse(&json) {
            Ok(config) if config.validate_boot().is_ok() => {
                log::info!("boot: using cached device config");
                return json;
            }
            Err(e) => log::warn!("boot: cached config parse failed: {}", e),
            Ok(_) => log::warn!("boot: cached config validation failed"),
        }
    }
    log::info!("boot: using embedded device.json");
    String::from(DEVICE_JSON)
}

fn init_wifi(
    radio: &'static esp_radio::Controller<'static>,
    wifi_periph: esp_hal::peripherals::WIFI<'static>,
) -> bool {
    slot::store_periph(wifi_periph);
    slot::set_radio(radio);
    match slot::with_wifi(|_| ()) {
        Ok(()) => {
            log::info!("wifi initialized");
            true
        }
        Err(e) => {
            log::error!("wifi init failed: {}", e);
            false
        }
    }
}

fn start_apps_loop(
    mut manager: ScreenManager,
    displays: &mut [Ili9225<SpiDmaDisplay<'_, '_>>; NUM_DISPLAYS],
) -> ! {
    manager.apply_rotations(displays);
    manager.blank_inactive(displays);
    loop {
        poll_wifi();
        poll_stack();
        poll_hub();
        manager.tick_once(displays);
        embassy_time::block_for(embassy_time::Duration::from_millis(20));
    }
}

fn init_heap() {
    esp_alloc::heap_allocator!(size: 160 * 1024);
    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 72 * 1024);
}

#[esp_rtos::main]
async fn main(_spawner: Spawner) {
    let peripherals = esp_hal::init(
        esp_hal::Config::default()
            .with_cpu_clock(CpuClock::max())
            .with_psram(esp_hal::psram::PsramConfig {
                size: esp_hal::psram::PsramSize::Size(8 * 1024 * 1024),
                core_clock: Some(
                    esp_hal::psram::SpiTimingConfigCoreClock::SpiTimingConfigCoreClock160m,
                ),
                flash_frequency: esp_hal::psram::FlashFreq::FlashFreq40m,
                ram_frequency: esp_hal::psram::SpiRamFreq::Freq80m,
            }),
    );
    let mut delay = Delay::new();

    init_heap();
    alloc_policy::init_psram(&peripherals.PSRAM);

    esp_println::logger::init_logger(log::LevelFilter::Info);
    diag::mark_boot();
    assert!(
        alloc_policy::smoke_test_psram(),
        "PSRAM read/write validation failed"
    );
    diag::log_heap("after-init-heap");
    log::info!("heap: 232 KiB internal + 8 MiB PSRAM; UI rendered in 16-row tiles");
    alloc_policy::log_policy();
    log::info!("dashdock: boot ({} displays)", NUM_DISPLAYS);

    let dc = Output::new(peripherals.GPIO40, Level::High, OutputConfig::default());
    let rst = Output::new(peripherals.GPIO39, Level::High, OutputConfig::default());
    let cs_config = OutputConfig::default().with_pull(Pull::Up);
    let cs0 = Output::new(peripherals.GPIO4, Level::High, cs_config);
    let cs1 = Output::new(peripherals.GPIO5, Level::High, cs_config);
    let cs2 = Output::new(peripherals.GPIO6, Level::High, cs_config);
    let cs3 = Output::new(peripherals.GPIO7, Level::High, cs_config);

    let (dma_tx_buf, dma_rx_buf) = make_dma_buffers!();

    let spi_bus = Spi::new(
        peripherals.SPI2,
        Config::default()
            .with_frequency(Rate::from_mhz(SPI_MHZ))
            .with_mode(Mode::_0),
    )
    .unwrap()
    .with_sck(peripherals.GPIO42)
    .with_mosi(peripherals.GPIO41)
    .with_dma(peripherals.DMA_CH0)
    .with_buffers(dma_rx_buf, dma_tx_buf);

    let shared = SharedSpiBus::new(spi_bus, dc, rst);

    let mut displays = [
        Ili9225::new(SpiDmaDisplay::new(&shared, cs0)),
        Ili9225::new(SpiDmaDisplay::new(&shared, cs1)),
        Ili9225::new(SpiDmaDisplay::new(&shared, cs2)),
        Ili9225::new(SpiDmaDisplay::new(&shared, cs3)),
    ];

    frame::init_ui_frame();
    diag::log_heap("after-ui-frame");
    displays[0].reset(&mut delay);
    for (i, d) in displays.iter_mut().enumerate() {
        d.init_registers(&mut delay);
        log::info!("Display {} ready", i);
    }
    setup_screen::blank_all_dark(&mut displays);
    diag::log_phase("displays blanked");
    for d in displays.iter_mut() {
        d.display_on();
    }

    // Paint boot UI before radio init (otherwise screens stay black if radio blocks).
    let mut early_loader = setup_screen::WifiBootLoader::new("dashdock");
    early_loader.set_phase(setup_screen::WifiBootPhase::Radio);
    early_loader.tick(&mut displays);

    diag::log_phase("starting RTOS");
    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0);

    diag::log_phase("initializing radio");
    let radio = match esp_radio::init() {
        Ok(ctrl) => {
            log::info!("radio initialized");
            RADIO.init(ctrl)
        }
        Err(e) => {
            log::error!("radio init failed: {:?}", e);
            setup_screen::show_boot_error(&mut displays, "Radio init failed");
            loop {
                Timer::after_secs(5).await;
            }
        }
    };
    diag::log_heap("after-radio");
    init_net_state();
    init_disconnect_tracking();

    let mut wifi_periph = Some(peripherals.WIFI);
    let mut rng = Rng::new();
    flash_slot::init(peripherals.FLASH);
    let _device_id = flash_slot::with_flash(|flash| device_id::ensure(flash, &mut rng));
    let boot_config_json = resolve_boot_config(
        flash_slot::with_flash(cached_config::load),
    );
    let stored_creds = flash_slot::with_flash(wifi_creds::load);

    let mut wifi_inited = false;

    // Build one shared internal engine and pre-compile every app before WiFi
    // claims its internal-only driver memory.
    let precompiled = if stored_creds.is_some() {
        diag::log_phase("screen manager precompile");
        match PrecompiledScreens::from_json(&boot_config_json) {
            Ok(p) => {
                diag::log_heap("after-precompile");
                Some(p)
            }
            Err(e) => {
                log::error!("precompile failed: {}", e);
                None
            }
        }
    } else {
        None
    };

    if stored_creds.is_some() {
        if let Some(w) = wifi_periph.take() {
            diag::log_phase("wifi init");
            wifi_inited = init_wifi(radio, w);
            diag::log_heap("after-wifi-init");
            if !wifi_inited {
                setup_screen::show_boot_error(&mut displays, "WiFi init failed");
                loop {
                    Timer::after_secs(5).await;
                }
            }
        }
    }

    let manager_early = precompiled.map(|p| {
        diag::log_phase("screen manager ready");
        p.into_manager()
    });

    let boot_mode = if let Some(creds) = stored_creds {
        log::info!(
            "stored WiFi credentials for {} — attempting connect",
            creds.ssid
        );
        match try_connect_sta(&creds, &mut displays).await {
            (ConnectOutcome::Connected, loader) => BootMode::Apps { loader },
            (ConnectOutcome::AuthFailed, _) => BootMode::Provision { clear_creds: true },
            (ConnectOutcome::Timeout, _) => BootMode::Provision { clear_creds: false },
        }
    } else {
        log::info!("no stored WiFi credentials");
        BootMode::Provision { clear_creds: false }
    };

    let mut bluetooth = Some(peripherals.BT);

    match boot_mode {
        BootMode::Apps { mut loader } => {
            log::info!("starting apps");
            let _ = bluetooth.take();

            log::info!("boot: loader online tick");
            loader.set_phase(WifiBootPhase::Online);
            loader.tick(&mut displays);
            Timer::after_millis(80).await;

            match manager_early {
                Some(mut manager) => {
                    log::info!("boot: screen manager ready");
                    manager.apply_rotations(&mut displays);
                    manager.blank_inactive(&mut displays);

                    loader.set_phase(WifiBootPhase::Loading);
                    let mut boot_iters = 0u32;
                    while !manager.all_bootstrapped() {
                        boot_iters += 1;
                        if boot_iters == 1 || boot_iters % 30 == 0 {
                            diag::log_heap("boot-apps");
                            log::info!("boot: loading apps (iter {})", boot_iters);
                        }
                        poll_wifi();
                        poll_stack();
                        let _ = manager.boot_paint_one(&mut displays);
                        loader.tick_masked(&mut displays, &manager.loader_mask());
                        Timer::after_millis(33).await;
                    }
                    diag::log_phase("all apps bootstrapped");

                    diag::log_phase("activating network stack");
                    if let Ok(Ok(())) = slot::with_wifi(|wifi| activate(wifi)) {
                        log::info!("network stack active");
                        hub_init();
                        // Sync hub config (set_config) before first full repaint.
                        for _ in 0..60 {
                            poll_wifi();
                            poll_stack();
                            poll_hub();
                            manager.poll_hub_updates(&mut displays);
                            Timer::after_millis(50).await;
                        }
                        diag::log_heap("net-active");
                    } else {
                        log::warn!("network stack skipped");
                    }

                    manager.finish_boot(&mut displays);
                    start_apps_loop(manager, &mut displays);
                }
                None => {
                    log::error!("screen manager missing");
                    setup_screen::show_boot_error(&mut displays, "App load failed");
                    loop {
                        Timer::after_secs(5).await;
                    }
                }
            }
        }
        BootMode::Provision { clear_creds } => {
            if clear_creds {
                log::warn!("clearing invalid WiFi credentials");
                let _ = flash_slot::with_flash(|flash| wifi_creds::clear(flash));
            }
            log::info!("BLE provisioning mode");
            if clear_creds {
                setup_screen::show_all(&mut displays);
            } else {
                setup_screen::show_retry(&mut displays);
            }
            if wifi_inited {
                prepare_for_ble().await;
            } else if let Some(w) = wifi_periph.take() {
                wifi_inited = init_wifi(radio, w);
            }
            if !wifi_inited {
                log::error!("BLE provisioning unavailable after WiFi init failure");
                setup_screen::show_boot_error(&mut displays, "WiFi/BLE init failed");
                loop {
                    Timer::after_secs(5).await;
                }
            }
            run_provisioning(radio, bluetooth.take().expect("bt for provisioning")).await;
        }
    }
}

async fn run_provisioning(
    radio: &'static esp_radio::Controller<'static>,
    bluetooth: esp_hal::peripherals::BT<'static>,
) {
    log::info!("starting BLE advertising");
    join(provisioning_worker(), async {
        let ble_connector = BleConnector::new(radio, bluetooth, Default::default()).unwrap();
        let ble_controller: ExternalController<_, 1> = ExternalController::new(ble_connector);
        run_ble_provisioning(ble_controller).await;
    })
    .await;
}
