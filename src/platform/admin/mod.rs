//! Admin HTTP API — app upload and config management (Phase 3).

pub mod apps;
pub mod auth;
pub mod config;

/// HTTP admin server — not yet wired to WiFi.
pub struct AdminServer;

impl AdminServer {
    pub const fn new() -> Self {
        Self
    }

    pub fn poll(&self) {
        // Phase 3: accept connections, route /admin/*
    }
}
