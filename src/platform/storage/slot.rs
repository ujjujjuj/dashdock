//! Flash access for credential storage.

use core::cell::RefCell;

use critical_section::Mutex;
use esp_hal::peripherals::FLASH;
use esp_storage::FlashStorage;

static FLASH: Mutex<RefCell<Option<FlashStorage>>> = Mutex::new(RefCell::new(None));

pub fn init(flash_periph: FLASH<'static>) {
    critical_section::with(|cs| {
        *FLASH.borrow_ref_mut(cs) = Some(FlashStorage::new(flash_periph));
    });
}

pub fn with_flash<R>(f: impl FnOnce(&mut FlashStorage) -> R) -> R {
    critical_section::with(|cs| f(FLASH.borrow_ref_mut(cs).as_mut().unwrap()))
}
