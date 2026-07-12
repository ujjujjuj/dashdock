//! WiFi station management for provisioning and status reporting.

pub mod connect;
pub mod hub;
pub mod hub_events;
pub mod slot;
pub mod stack;
pub mod wifi;

pub use connect::try_connect_sta;
pub use hub::{connected as hub_connected, init as hub_init, poll as poll_hub, rpc as hub_rpc, RpcResponse};
pub use slot::{
    ensure, poll_scan_request, prepare_for_ble, request_scan, run_pending_scan, scan_response,
    set_radio, store_periph, with_wifi,
};
pub use stack::{
    activate, deactivate, device_id, http_get, http_post, is_active, poll as poll_stack, HttpResponse,
};
pub use wifi::{
    init_disconnect_tracking, init_net_state, net_state_mut, ConnectOutcome, NetSnapshot, NetState,
    WifiManager,
};

/// Background task: deferred BLE scan requests (WiFi init happens at boot).
pub async fn provisioning_worker() {
    loop {
        run_pending_scan().await;
        embassy_time::Timer::after_millis(100).await;
    }
}
