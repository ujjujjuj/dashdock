//! App bundle upload, validate, install (Phase 3).

pub struct AppStore;

impl AppStore {
    pub fn list_apps() -> &'static [(&'static str, &'static str)] {
        &[("clock", "1.0.0")]
    }
}
