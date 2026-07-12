//! Cached hub `device.json` in flash — used at boot before SSE sync.

use alloc::string::String;

use esp_storage::FlashStorage;

use super::partition::{self, CONFIG_OFFSET};

const MAGIC: u32 = 0x4553_5043; // "ESPC"
const MAX_LEN: usize = 3584;

#[repr(C)]
#[derive(Clone, Copy)]
struct StoredConfig {
    magic: u32,
    len: u16,
    _pad: u16,
    json: [u8; MAX_LEN],
}

impl StoredConfig {
    const fn empty() -> Self {
        Self {
            magic: 0,
            len: 0,
            _pad: 0,
            json: [0; MAX_LEN],
        }
    }

    fn to_string(&self) -> Option<String> {
        if self.magic != MAGIC {
            return None;
        }
        let len = self.len as usize;
        if len == 0 || len > MAX_LEN {
            return None;
        }
        core::str::from_utf8(&self.json[..len])
            .ok()
            .map(String::from)
    }
}

pub fn load(flash: &mut FlashStorage) -> Option<String> {
    let mut raw = StoredConfig::empty();
    partition::read_at(flash, CONFIG_OFFSET, stored_bytes_mut(&mut raw)).ok()?;
    raw.to_string()
}

pub fn save(flash: &mut FlashStorage, json: &str) -> Result<(), &'static str> {
    if json.len() > MAX_LEN {
        return Err("device config too large");
    }
    let mut stored = StoredConfig::empty();
    stored.magic = MAGIC;
    stored.len = json.len() as u16;
    stored.json[..json.len()].copy_from_slice(json.as_bytes());
    partition::write_at(flash, CONFIG_OFFSET, stored_bytes(&stored))
}

fn stored_bytes(stored: &StoredConfig) -> &[u8] {
    unsafe {
        core::slice::from_raw_parts(
            (stored as *const StoredConfig).cast::<u8>(),
            core::mem::size_of::<StoredConfig>(),
        )
    }
}

fn stored_bytes_mut(stored: &mut StoredConfig) -> &mut [u8] {
    unsafe {
        core::slice::from_raw_parts_mut(
            (stored as *mut StoredConfig).cast::<u8>(),
            core::mem::size_of::<StoredConfig>(),
        )
    }
}
