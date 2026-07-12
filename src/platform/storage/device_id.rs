//! Persistent random device id — used as hub `client_id`.

use alloc::string::String;
use core::cell::RefCell;

use critical_section::Mutex;
use esp_hal::rng::Rng;
use esp_storage::FlashStorage;

use super::partition::{self, DEVICE_ID_OFFSET};

const MAGIC: u32 = 0x4553_5049; // "ESPI"
const ID_LEN: usize = 36;

static CACHED_ID: Mutex<RefCell<Option<String>>> = Mutex::new(RefCell::new(None));

#[repr(C)]
#[derive(Clone, Copy)]
struct StoredId {
    magic: u32,
    id: [u8; ID_LEN],
}

impl StoredId {
    const fn empty() -> Self {
        Self {
            magic: 0,
            id: [0; ID_LEN],
        }
    }

    fn to_string(&self) -> Option<String> {
        if self.magic != MAGIC {
            return None;
        }
        let end = self.id.iter().position(|&b| b == 0).unwrap_or(ID_LEN);
        if end == 0 {
            return None;
        }
        core::str::from_utf8(&self.id[..end]).ok().map(String::from)
    }
}

/// Load from flash or generate, persist, and cache in RAM. Call once at boot.
pub fn ensure(flash: &mut FlashStorage, rng: &mut Rng) -> String {
    if let Some(id) = load(flash) {
        cache(&id);
        return id;
    }
    let id = generate(rng);
    let _ = save(flash, &id);
    cache(&id);
    log::info!("device: new id {}", id);
    id
}

pub fn get() -> Option<String> {
    critical_section::with(|cs| CACHED_ID.borrow_ref(cs).clone())
}

fn cache(id: &str) {
    critical_section::with(|cs| {
        *CACHED_ID.borrow_ref_mut(cs) = Some(String::from(id));
    });
}

pub fn load(flash: &mut FlashStorage) -> Option<String> {
    let mut raw = StoredId::empty();
    partition::read_at(flash, DEVICE_ID_OFFSET, stored_bytes_mut(&mut raw)).ok()?;
    raw.to_string()
}

pub fn save(flash: &mut FlashStorage, id: &str) -> Result<(), &'static str> {
    if id.len() > ID_LEN {
        return Err("device id too long");
    }
    let mut stored = StoredId::empty();
    stored.magic = MAGIC;
    stored.id[..id.len()].copy_from_slice(id.as_bytes());
    partition::write_at(flash, DEVICE_ID_OFFSET, stored_bytes(&stored))
}

fn generate(rng: &mut Rng) -> String {
    let mut bytes = [0u8; 16];
    for b in bytes.iter_mut() {
        *b = (rng.random() & 0xFF) as u8;
    }
    bytes[6] = (bytes[6] & 0x0F) | 0x40;
    bytes[8] = (bytes[8] & 0x3F) | 0x80;
    alloc::format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0],
        bytes[1],
        bytes[2],
        bytes[3],
        bytes[4],
        bytes[5],
        bytes[6],
        bytes[7],
        bytes[8],
        bytes[9],
        bytes[10],
        bytes[11],
        bytes[12],
        bytes[13],
        bytes[14],
        bytes[15],
    )
}

fn stored_bytes(stored: &StoredId) -> &[u8] {
    unsafe {
        core::slice::from_raw_parts(
            (stored as *const StoredId).cast::<u8>(),
            core::mem::size_of::<StoredId>(),
        )
    }
}

fn stored_bytes_mut(stored: &mut StoredId) -> &mut [u8] {
    unsafe {
        core::slice::from_raw_parts_mut(
            (stored as *mut StoredId).cast::<u8>(),
            core::mem::size_of::<StoredId>(),
        )
    }
}
