//! Bearer token gate for `/admin/*` routes (Phase 3).

pub struct AdminAuth;

impl AdminAuth {
    pub fn check_token(_auth_header: &str) -> bool {
        false
    }
}
