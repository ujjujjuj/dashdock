//! BLE GATT UUIDs and command bytes for shell clients.

/// Primary provisioning service.
pub const SERVICE_UUID: &str = "12345678-1234-5678-1234-56789abcdef0";

/// Write `0x01` to trigger a WiFi scan; read returns JSON AP list.
pub const WIFI_SCAN_UUID: &str = "12345678-1234-5678-1234-56789abcdef1";

/// Write JSON `{"ssid":"...","password":"...","bssid":"aa:bb:..."}` (bssid optional).
pub const WIFI_CONFIG_UUID: &str = "12345678-1234-5678-1234-56789abcdef2";

/// Read JSON `{"state":"...","ssid":"...","ip":"...","rssi":...,"error":"..."}`.
pub const NET_STATUS_UUID: &str = "12345678-1234-5678-1234-56789abcdef3";

pub const SCAN_TRIGGER: u8 = 0x01;
