//! `device.json` CRUD via admin API (Phase 3).

pub struct ConfigStore;

impl ConfigStore {
    pub fn get_device_json() -> &'static str {
        crate::platform::embedded::DEVICE_JSON
    }
}
