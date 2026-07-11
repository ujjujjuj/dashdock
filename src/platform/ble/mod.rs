//! BLE GATT provisioning service (WiFi scan, credentials, status).

pub mod gatt;
pub mod protocol;

pub use gatt::run_ble_provisioning;
pub const DEVICE_NAME: &str = "espdisplay";
