//! WiFi scan, connect, and status for BLE provisioning.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use core::cell::RefCell;
use core::sync::atomic::{AtomicU8, Ordering};

use critical_section::Mutex;
use esp_hal::time::{Duration, Instant};
use esp_radio::wifi::event::EventExt;
use esp_radio::wifi::{
    event::StaDisconnected, sta_state, AuthMethod, ClientConfig, ModeConfig, ScanConfig,
    WifiController, WifiDevice, WifiStaState,
};

use crate::platform::storage::wifi_creds::WifiCredentials;

const SCAN_MAX: usize = 16;
/// macOS/CoreBluetooth GATT reads top out around 750 bytes — stay under that.
const SCAN_JSON_MAX: usize = 680;

/// ESP-IDF disconnect reasons that indicate wrong credentials.
const REASON_4WAY_HANDSHAKE_TIMEOUT: u8 = 15;
const REASON_8021X_AUTH_FAILED: u8 = 23;
const REASON_AUTH_FAIL: u8 = 202;

static LAST_DISCONNECT_REASON: AtomicU8 = AtomicU8::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectOutcome {
    Connected,
    AuthFailed,
    Timeout,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkState {
    Disconnected,
    Connecting,
    Connected,
    Failed,
}

#[derive(Clone, Debug)]
pub struct ApRecord {
    pub ssid: String,
    pub bssid: String,
    pub rssi: i8,
    pub auth: String,
}

#[derive(Clone, Debug)]
pub struct NetSnapshot {
    pub state: String,
    pub ssid: String,
    pub ip: String,
    pub rssi: i8,
    pub error: String,
}

pub struct NetState {
    pub link: LinkState,
    pub ssid: String,
    pub ip: String,
    pub rssi: i8,
    pub error: String,
    pub auth_failure: bool,
    pub scan_results: Vec<ApRecord>,
}

impl NetState {
    pub fn new() -> Self {
        Self {
            link: LinkState::Disconnected,
            ssid: String::new(),
            ip: String::new(),
            rssi: 0,
            error: String::new(),
            auth_failure: false,
            scan_results: Vec::new(),
        }
    }

    pub fn snapshot(&self) -> NetSnapshot {
        let state = match self.link {
            LinkState::Disconnected => "disconnected",
            LinkState::Connecting => "connecting",
            LinkState::Connected => "connected",
            LinkState::Failed => "failed",
        };
        NetSnapshot {
            state: String::from(state),
            ssid: self.ssid.clone(),
            ip: self.ip.clone(),
            rssi: self.rssi,
            error: self.error.clone(),
        }
    }
}

pub struct WifiManager<'d> {
    controller: WifiController<'d>,
    device: Option<WifiDevice<'d>>,
    last_poll: Instant,
}

impl<'d> WifiManager<'d> {
    pub fn new(
        radio: &'d esp_radio::Controller<'d>,
        wifi_periph: esp_hal::peripherals::WIFI<'d>,
    ) -> Result<Self, esp_radio::wifi::WifiError> {
        let (mut controller, interfaces) =
            esp_radio::wifi::new(radio, wifi_periph, Default::default())?;
        let device = interfaces.sta;

        controller.set_power_saving(esp_radio::wifi::PowerSaveMode::None)?;

        Ok(Self {
            controller,
            device: Some(device),
            last_poll: Instant::now(),
        })
    }

    pub fn take_device(&mut self) -> Option<WifiDevice<'d>> {
        self.device.take()
    }

    pub fn restore_device(&mut self, device: WifiDevice<'d>) {
        self.device = Some(device);
    }

    pub fn has_device(&self) -> bool {
        self.device.is_some()
    }

    pub async fn prepare_for_ble(&mut self) -> Result<(), &'static str> {
        log::info!("wifi: stopping STA for BLE coexistence");
        let _ = self.controller.disconnect();
        if self.controller.is_started().unwrap_or(false) {
            self.controller.stop_async().await.map_err(|e| {
                log::error!("wifi stop error: {:?}", e);
                "wifi stop failed"
            })?;
        }
        self.controller.set_config(&ModeConfig::None).map_err(|e| {
            log::error!("wifi disable error: {:?}", e);
            "wifi disable failed"
        })?;
        log::info!("wifi: radio released for BLE");
        Ok(())
    }

    pub fn ensure_sta_started(&mut self) -> Result<(), &'static str> {
        self.controller
            .set_config(&ModeConfig::Client(ClientConfig::default()))
            .map_err(|e| {
                log::error!("wifi set_config error: {:?}", e);
                "set_config failed"
            })?;
        if !self.controller.is_started().unwrap_or(false) {
            self.controller.start().map_err(|e| {
                log::error!("wifi start error: {:?}", e);
                "wifi start failed"
            })?;
        }
        Ok(())
    }

    pub async fn scan_aps(&mut self) -> Result<alloc::vec::Vec<ApRecord>, &'static str> {
        self.ensure_sta_started()?;

        let scan_config = ScanConfig::default().with_max(SCAN_MAX);
        let results = self
            .controller
            .scan_with_config_async(scan_config)
            .await
            .map_err(|e| {
                log::error!("wifi scan error: {:?}", e);
                "scan failed"
            })?;

        let mut aps = alloc::vec::Vec::new();
        for ap in results {
            let ssid = ap.ssid.trim_end_matches('\0').to_string();
            if ssid.is_empty() {
                continue;
            }
            aps.push(ApRecord {
                ssid,
                bssid: format_bssid(&ap.bssid),
                rssi: ap.signal_strength,
                auth: auth_label(ap.auth_method.unwrap_or(AuthMethod::None)),
            });
        }
        Ok(aps)
    }

    pub fn scan(&mut self, state: &mut NetState) -> Result<(), &'static str> {
        self.ensure_sta_started()?;

        let scan_config = ScanConfig::default().with_max(SCAN_MAX);
        let results = self
            .controller
            .scan_with_config(scan_config)
            .map_err(|_| "scan failed")?;

        state.scan_results.clear();
        for ap in results {
            let ssid = ap.ssid.trim_end_matches('\0').to_string();
            if ssid.is_empty() {
                continue;
            }
            state.scan_results.push(ApRecord {
                ssid,
                bssid: format_bssid(&ap.bssid),
                rssi: ap.signal_strength,
                auth: auth_label(ap.auth_method.unwrap_or(AuthMethod::None)),
            });
        }
        Ok(())
    }

    /// Update link state before radio ops. Must not be called from inside `net_state_mut`
    /// while blocking WiFi driver calls run (deadlocks `set_config`).
    pub fn prepare_connect_state(creds: &WifiCredentials, state: &mut NetState) {
        reset_disconnect_reason();
        state.link = LinkState::Connecting;
        state.error.clear();
        state.auth_failure = false;
        state.ssid = creds.ssid.clone();
        state.ip.clear();
    }

    pub fn begin_connect_state(&self, creds: &WifiCredentials, state: &mut NetState) {
        Self::prepare_connect_state(creds, state);
    }

    /// Boot-time STA connect: `set_config` with real credentials, then start + connect.
    /// Call only outside `net_state_mut` — esp_wifi may context-switch internally.
    pub async fn kickoff_sta_connect_async(
        &mut self,
        creds: &WifiCredentials,
    ) -> Result<(), &'static str> {
        if self.controller.is_started().unwrap_or(false) {
            let _ = self.controller.disconnect();
            self.controller.stop_async().await.map_err(|e| {
                log::error!("wifi stop error: {:?}", e);
                "wifi stop failed"
            })?;
            log::info!("wifi: sta stopped for reconfigure");
        }
        self.apply_client_config(creds)?;
        self.controller.start_async().await.map_err(|e| {
            log::error!("wifi start error: {:?}", e);
            "wifi start failed"
        })?;
        log::info!("wifi: sta started");
        log::info!("wifi: connect()");
        self.controller.connect().map_err(|e| {
            log::error!("wifi connect error: {:?}", e);
            "connect failed"
        })?;
        log::info!("wifi: connect kicked off");
        Ok(())
    }

    pub fn connect(
        &mut self,
        creds: &WifiCredentials,
        state: &mut NetState,
    ) -> Result<(), &'static str> {
        self.begin_connect_state(creds, state);
        self.apply_client_config(creds)?;
        self.controller.connect().map_err(|e| {
            log::error!("wifi connect error: {:?}", e);
            "connect failed"
        })?;
        Ok(())
    }

    pub fn apply_client_config(&mut self, creds: &WifiCredentials) -> Result<(), &'static str> {
        let client = ClientConfig::default()
            .with_ssid(creds.ssid.as_str().into())
            .with_password(creds.password.as_str().into());

        log::info!("wifi: set_config");
        self.controller
            .set_config(&ModeConfig::Client(client))
            .map_err(|e| {
                log::error!("wifi set_config error: {:?}", e);
                "set_config failed"
            })?;
        log::info!("wifi: set_config ok");

        Ok(())
    }

    pub async fn start_and_connect_async(&mut self) -> Result<(), esp_radio::wifi::WifiError> {
        if !self.controller.is_started().unwrap_or(false) {
            log::info!("wifi: start_async");
            self.controller.start_async().await?;
        }
        log::info!("wifi: connect_async");
        self.controller.connect_async().await
    }

    pub fn poll(&mut self, state: &mut NetState) {
        if state.link == LinkState::Connecting {
            if matches!(sta_state(), WifiStaState::Connected) {
                state.link = LinkState::Connected;
                state.error.clear();
                state.auth_failure = false;
            } else if matches!(sta_state(), WifiStaState::Disconnected) {
                let reason = last_disconnect_reason();
                if is_definitive_auth_failure(reason) {
                    state.link = LinkState::Failed;
                    state.auth_failure = true;
                    state.error = String::from("authentication failed");
                    log::warn!("wifi auth failed (reason {})", reason);
                }
            }
        }

        if state.link == LinkState::Connected && !matches!(sta_state(), WifiStaState::Connected) {
            state.link = LinkState::Disconnected;
            state.ip.clear();
        }

        if self.last_poll.elapsed() > Duration::from_millis(250) {
            self.last_poll = Instant::now();
            let _ = &self.device;
        }
    }
}

fn format_bssid(bytes: &[u8; 6]) -> String {
    alloc::format!(
        "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
        bytes[0],
        bytes[1],
        bytes[2],
        bytes[3],
        bytes[4],
        bytes[5]
    )
}

fn auth_label(auth: AuthMethod) -> String {
    String::from(match auth {
        AuthMethod::None => "open",
        AuthMethod::Wep => "wep",
        AuthMethod::Wpa => "wpa",
        AuthMethod::Wpa2Personal => "wpa2",
        AuthMethod::WpaWpa2Personal => "wpa_mixed",
        AuthMethod::Wpa2Enterprise => "wpa2_enterprise",
        AuthMethod::Wpa3Personal => "wpa3",
        AuthMethod::Wpa2Wpa3Personal => "wpa2_wpa3",
        AuthMethod::WapiPersonal => "wapi",
        _ => "unknown",
    })
}

pub static NET_STATE: Mutex<RefCell<Option<NetState>>> = Mutex::new(RefCell::new(None));

pub fn init_disconnect_tracking() {
    StaDisconnected::update_handler(|event| {
        let reason = event.reason();
        LAST_DISCONNECT_REASON.store(reason, Ordering::Relaxed);
        log::info!("wifi disconnected (reason {})", reason);
    });
}

fn reset_disconnect_reason() {
    LAST_DISCONNECT_REASON.store(0, Ordering::Relaxed);
}

pub fn last_disconnect_reason_for_connect() -> u8 {
    last_disconnect_reason()
}

pub fn reset_disconnect_reason_for_connect() {
    reset_disconnect_reason();
}

fn last_disconnect_reason() -> u8 {
    LAST_DISCONNECT_REASON.load(Ordering::Relaxed)
}

fn is_definitive_auth_failure(reason: u8) -> bool {
    matches!(
        reason,
        REASON_4WAY_HANDSHAKE_TIMEOUT | REASON_8021X_AUTH_FAILED | REASON_AUTH_FAIL
    )
}

pub fn init_net_state() {
    critical_section::with(|cs| {
        *NET_STATE.borrow_ref_mut(cs) = Some(NetState::new());
    });
}

pub fn net_state_mut<R>(f: impl FnOnce(&mut NetState) -> R) -> R {
    critical_section::with(|cs| f(NET_STATE.borrow_ref_mut(cs).as_mut().unwrap()))
}

pub fn scan_results_json(state: &NetState) -> String {
    let mut aps = state.scan_results.clone();
    aps.sort_by(|a, b| b.rssi.cmp(&a.rssi));

    let mut entries: alloc::vec::Vec<String> = alloc::vec::Vec::new();
    for ap in &aps {
        let entry = alloc::format!(
            "{{\"ssid\":\"{}\",\"bssid\":\"{}\",\"rssi\":{}}}",
            json_escape(&ap.ssid),
            ap.bssid,
            ap.rssi,
        );
        let mut trial = String::from("{\"aps\":[");
        for (i, e) in entries.iter().enumerate() {
            if i > 0 {
                trial.push(',');
            }
            trial.push_str(e);
        }
        if !entries.is_empty() {
            trial.push(',');
        }
        trial.push_str(&entry);
        trial.push_str("]}");
        if trial.len() > SCAN_JSON_MAX {
            break;
        }
        entries.push(entry);
        if entries.len() >= SCAN_MAX {
            break;
        }
    }

    let mut out = String::from("{\"aps\":[");
    for (i, entry) in entries.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(entry);
    }
    out.push_str("]}");
    out
}

pub fn status_json(snapshot: &NetSnapshot) -> String {
    alloc::format!(
        "{{\"state\":\"{}\",\"ssid\":\"{}\",\"ip\":\"{}\",\"rssi\":{},\"error\":\"{}\"}}",
        snapshot.state,
        json_escape(&snapshot.ssid),
        snapshot.ip,
        snapshot.rssi,
        json_escape(&snapshot.error)
    )
}

fn json_escape(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        match ch {
            '"' | '\\' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}
