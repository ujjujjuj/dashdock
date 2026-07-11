//! Global WiFi manager slot (shared between BLE provisioning and main loop).

use core::cell::RefCell;
use core::sync::atomic::{AtomicBool, Ordering};

use critical_section::Mutex;
use esp_hal::peripherals::WIFI;
use esp_radio::Controller;
use static_cell::StaticCell;

use super::wifi::{net_state_mut, WifiManager};

static WIFI_PERIPH: StaticCell<WIFI<'static>> = StaticCell::new();
static WIFI_HANDLE: Mutex<RefCell<Option<&'static mut WIFI<'static>>>> =
    Mutex::new(RefCell::new(None));
static RADIO: Mutex<RefCell<Option<&'static Controller<'static>>>> = Mutex::new(RefCell::new(None));
static WIFI: Mutex<RefCell<Option<WifiManager<'static>>>> = Mutex::new(RefCell::new(None));
static SCAN_REQUESTED: AtomicBool = AtomicBool::new(false);

pub fn store_periph(wifi_periph: WIFI<'static>) {
    let wifi: &'static mut WIFI<'static> = WIFI_PERIPH.init(wifi_periph);
    critical_section::with(|cs| {
        *WIFI_HANDLE.borrow_ref_mut(cs) = Some(wifi);
    });
}

pub fn set_radio(radio: &'static Controller<'static>) {
    critical_section::with(|cs| {
        *RADIO.borrow_ref_mut(cs) = Some(radio);
    });
}

pub fn request_scan() {
    SCAN_REQUESTED.store(true, Ordering::Relaxed);
}

pub fn poll_scan_request() {}

pub async fn run_pending_scan() {
    if !SCAN_REQUESTED.swap(false, Ordering::Relaxed) {
        return;
    }

    let scan_result: Result<alloc::vec::Vec<super::wifi::ApRecord>, &'static str> = async {
        ensure()?;
        let wifi: *mut WifiManager<'static> = critical_section::with(|cs| {
            WIFI.borrow_ref_mut(cs)
                .as_mut()
                .map(|w| w as *mut _)
                .ok_or("wifi missing")
        })?;
        unsafe { (&mut *wifi).scan_aps().await }
    }
    .await;

    net_state_mut(|state| {
        match scan_result {
            Ok(aps) => {
                state.scan_results = aps;
                state.error.clear();
                log::info!("wifi scan: {} networks", state.scan_results.len());
            }
            Err(e) => {
                state.error = alloc::string::String::from(e);
                log::warn!("wifi scan failed: {}", e);
            }
        }
        set_scan_response(super::wifi::scan_results_json(state));
    });
}

static SCAN_RESPONSE: Mutex<RefCell<alloc::string::String>> =
    Mutex::new(RefCell::new(alloc::string::String::new()));

pub fn set_scan_response(json: alloc::string::String) {
    critical_section::with(|cs| {
        *SCAN_RESPONSE.borrow_ref_mut(cs) = json;
    });
}

pub fn scan_response() -> alloc::string::String {
    critical_section::with(|cs| SCAN_RESPONSE.borrow_ref(cs).clone())
}

pub async fn prepare_for_ble() {
    let _ = with_wifi(|wifi| {
        super::stack::deactivate(wifi);
        Ok::<(), &str>(())
    });

    let ok = async {
        ensure().ok()?;
        let wifi = wifi_ptr_mut()?;
        unsafe { (&mut *wifi).prepare_for_ble().await.ok() }
    }
    .await
    .is_some();

    if ok {
        super::wifi::net_state_mut(|state| {
            state.link = super::wifi::LinkState::Disconnected;
            state.error.clear();
            state.auth_failure = false;
            state.ip.clear();
        });
    } else {
        log::warn!("wifi: prepare_for_ble skipped (wifi not initialized)");
    }
}

pub fn ensure() -> Result<(), &'static str> {
    let already = critical_section::with(|cs| WIFI.borrow_ref(cs).is_some());
    if already {
        return Ok(());
    }

    let (radio, wifi_owned) = critical_section::with(|cs| {
        let radio = RADIO.borrow_ref(cs).ok_or("radio not set")?;
        let wifi_periph = WIFI_HANDLE
            .borrow_ref_mut(cs)
            .take()
            .ok_or("wifi periph not set")?;
        // SAFETY: `wifi_periph` is only taken once; slot is consumed by `wifi::new`.
        let wifi_owned = unsafe { core::ptr::read(wifi_periph) };
        Ok((radio, wifi_owned))
    })?;

    log::info!("wifi: ensure");
    let manager = WifiManager::new(radio, wifi_owned).map_err(|e| {
        log::error!("wifi::new error: {:?}", e);
        "wifi init failed"
    })?;

    critical_section::with(|cs| {
        *WIFI.borrow_ref_mut(cs) = Some(manager);
    });
    Ok(())
}

pub fn with_wifi<R>(f: impl FnOnce(&mut WifiManager<'static>) -> R) -> Result<R, &'static str> {
    ensure()?;
    let wifi = wifi_ptr_mut().ok_or("wifi missing")?;
    // SAFETY: WiFi ops run from the executor thread (not nested in critical sections).
    Ok(unsafe { f(&mut *wifi) })
}

pub fn wifi_ptr_mut() -> Option<*mut WifiManager<'static>> {
    critical_section::with(|cs| WIFI.borrow_ref_mut(cs).as_mut().map(|w| w as *mut _))
}
