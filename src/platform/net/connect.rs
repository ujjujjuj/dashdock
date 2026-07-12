//! Boot-time WiFi connect (async event wait + timeout).

use embassy_time::Timer;
use esp_hal::time::{Duration, Instant};

use esp_radio::wifi::{sta_state, WifiStaState};

use super::slot;
use super::wifi::{
    last_disconnect_reason_for_connect, net_state_mut, ConnectOutcome, LinkState, WifiManager,
};
use crate::drivers::ili9225::Ili9225;
use crate::drivers::spi_dma::DisplayBus;
use crate::platform::setup_screen::{WifiBootLoader, WifiBootPhase};
use crate::platform::storage::wifi_creds::WifiCredentials;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(25);
const CONNECT_ATTEMPTS: u32 = 3;
const LOADER_FRAME_MS: u64 = 33;

pub async fn try_connect_sta<B: DisplayBus>(
    creds: &WifiCredentials,
    displays: &mut [Ili9225<B>; 4],
) -> (ConnectOutcome, WifiBootLoader) {
    let mut loader = WifiBootLoader::new(&creds.ssid);
    let mut last = ConnectOutcome::Timeout;
    for attempt in 1..=CONNECT_ATTEMPTS {
        if attempt > 1 {
            log::info!("wifi: retry {}/{}", attempt, CONNECT_ATTEMPTS);
            loader.set_phase(WifiBootPhase::Joining);
            loader.tick(displays);
            Timer::after_secs(1).await;
        }
        last = try_connect_sta_once(creds, displays, &mut loader).await;
        match last {
            ConnectOutcome::Connected | ConnectOutcome::AuthFailed => {
                return (last, loader);
            }
            ConnectOutcome::Timeout => {}
        }
    }
    (last, loader)
}

async fn try_connect_sta_once<B: DisplayBus>(
    creds: &WifiCredentials,
    displays: &mut [Ili9225<B>; 4],
    loader: &mut WifiBootLoader,
) -> ConnectOutcome {
    let started = Instant::now();
    log::info!("wifi: starting connection attempt");

    loader.set_phase(WifiBootPhase::Radio);
    loader.tick(displays);
    await_loader_frame().await;

    loader.set_phase(WifiBootPhase::Joining);
    loader.tick(displays);
    await_loader_frame().await;

    net_state_mut(|state| WifiManager::prepare_connect_state(creds, state));

    let kickoff_ok = async {
        slot::ensure().ok()?;
        let wifi = slot::wifi_ptr_mut()?;
        unsafe { (&mut *wifi).kickoff_sta_connect_async(creds).await.ok() }
    }
    .await
    .is_some();

    if !kickoff_ok {
        log::error!("wifi: kickoff failed");
        return ConnectOutcome::Timeout;
    }

    let mut polls = 0u32;
    loop {
        let _ = slot::with_wifi(|wifi| net_state_mut(|state| wifi.poll(state)));
        loader.tick(displays);
        polls = polls.wrapping_add(1);

        if matches!(sta_state(), WifiStaState::Connected) {
            net_state_mut(|s| {
                s.link = LinkState::Connected;
                s.error.clear();
                s.auth_failure = false;
            });
            log::info!("wifi connected to {} (polls={})", creds.ssid, polls);
            return ConnectOutcome::Connected;
        }

        if polls % 50 == 0 {
            log::info!("wifi: still connecting, sta_state={:?}", sta_state());
        }

        let reason = last_disconnect_reason_for_connect();
        if is_definitive_auth_failure(reason) {
            net_state_mut(|s| {
                s.link = LinkState::Failed;
                s.auth_failure = true;
                s.error = alloc::string::String::from("authentication failed");
            });
            log::warn!("wifi auth failed (reason {})", reason);
            return ConnectOutcome::AuthFailed;
        }

        if started.elapsed() >= CONNECT_TIMEOUT {
            log::warn!(
                "wifi connect timed out after {}s (sta_state={:?})",
                CONNECT_TIMEOUT.as_secs(),
                sta_state()
            );
            net_state_mut(|s| {
                s.link = LinkState::Failed;
                s.error = alloc::string::String::from("connect timeout");
            });
            return ConnectOutcome::Timeout;
        }

        await_loader_frame().await;
    }
}

async fn await_loader_frame() {
    Timer::after_millis(LOADER_FRAME_MS).await;
}

fn is_definitive_auth_failure(reason: u8) -> bool {
    matches!(reason, 15 | 23 | 202)
}
