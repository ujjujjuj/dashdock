//! Deferred hub `set_config` — applied from the main loop where displays are available.

use alloc::string::String;
use core::cell::RefCell;

use critical_section::Mutex;

static PENDING: Mutex<RefCell<Option<String>>> = Mutex::new(RefCell::new(None));

pub fn schedule(json: String) {
    critical_section::with(|cs| {
        *PENDING.borrow_ref_mut(cs) = Some(json);
    });
    log::info!("config: update scheduled");
}

pub fn take() -> Option<String> {
    critical_section::with(|cs| PENDING.borrow_ref_mut(cs).take())
}
