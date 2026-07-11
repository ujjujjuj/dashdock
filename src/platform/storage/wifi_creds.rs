//! WiFi credentials persisted in the `storage` partition (see `partitions.csv`).

use alloc::string::String;
use core::mem::size_of;

use embedded_storage::nor_flash::NorFlash;
use embedded_storage::{ReadStorage, Storage};
use esp_bootloader_esp_idf::partitions;
use esp_storage::FlashStorage;

const MAGIC: u32 = 0x4553_5057; // "ESPW"
const STORAGE_SUBTYPE: u8 = 0x82;

#[derive(Clone, Debug)]
pub struct WifiCredentials {
    pub ssid: String,
    pub password: String,
    pub bssid: Option<[u8; 6]>,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct StoredCreds {
    magic: u32,
    ssid_len: u8,
    pass_len: u8,
    has_bssid: u8,
    _pad: u8,
    bssid: [u8; 6],
    ssid: [u8; 32],
    password: [u8; 64],
}

impl StoredCreds {
    const fn empty() -> Self {
        Self {
            magic: 0,
            ssid_len: 0,
            pass_len: 0,
            has_bssid: 0,
            _pad: 0,
            bssid: [0; 6],
            ssid: [0; 32],
            password: [0; 64],
        }
    }

    fn from_wifi(creds: &WifiCredentials) -> Result<Self, &'static str> {
        if creds.ssid.len() > 32 {
            return Err("ssid too long");
        }
        if creds.password.len() > 64 {
            return Err("password too long");
        }

        let mut stored = Self::empty();
        stored.magic = MAGIC;
        stored.ssid_len = creds.ssid.len() as u8;
        stored.pass_len = creds.password.len() as u8;
        stored.ssid[..creds.ssid.len()].copy_from_slice(creds.ssid.as_bytes());
        stored.password[..creds.password.len()].copy_from_slice(creds.password.as_bytes());

        if let Some(bssid) = creds.bssid {
            stored.has_bssid = 1;
            stored.bssid = bssid;
        }

        Ok(stored)
    }

    fn to_wifi(&self) -> Option<WifiCredentials> {
        if self.magic != MAGIC {
            return None;
        }
        let ssid_len = self.ssid_len as usize;
        let pass_len = self.pass_len as usize;
        if ssid_len == 0 || ssid_len > 32 || pass_len > 64 {
            return None;
        }

        let ssid = core::str::from_utf8(&self.ssid[..ssid_len]).ok()?;
        let password = core::str::from_utf8(&self.password[..pass_len]).ok()?;
        let bssid = if self.has_bssid != 0 {
            Some(self.bssid)
        } else {
            None
        };

        Some(WifiCredentials {
            ssid: String::from(ssid),
            password: String::from(password),
            bssid,
        })
    }
}

fn storage_offset(flash: &mut FlashStorage) -> Option<u32> {
    let mut pt_mem = [0u8; partitions::PARTITION_TABLE_MAX_LEN];
    let pt = partitions::read_partition_table(flash, &mut pt_mem).ok()?;
    for i in 0..pt.len() {
        let part = pt.get_partition(i).ok()?;
        if part.raw_subtype() == STORAGE_SUBTYPE {
            return Some(part.offset());
        }
    }
    None
}

pub fn load(flash: &mut FlashStorage) -> Option<WifiCredentials> {
    let offset = storage_offset(flash)?;
    let mut raw = StoredCreds::empty();
    flash.read(offset, stored_as_bytes_mut(&mut raw)).ok()?;
    raw.to_wifi()
}

pub fn save(flash: &mut FlashStorage, creds: &WifiCredentials) -> Result<(), &'static str> {
    let offset = storage_offset(flash).ok_or("storage partition missing")?;
    let stored = StoredCreds::from_wifi(creds)?;
    let sector = offset & !0xFFF;
    NorFlash::erase(flash, sector, sector + 0x1000).map_err(|_| "erase failed")?;
    Storage::write(flash, offset, stored_as_bytes(&stored)).map_err(|_| "write failed")?;
    Ok(())
}

pub fn clear(flash: &mut FlashStorage) -> Result<(), &'static str> {
    let offset = storage_offset(flash).ok_or("storage partition missing")?;
    let sector = offset & !0xFFF;
    NorFlash::erase(flash, sector, sector + 0x1000).map_err(|_| "erase failed")?;
    Ok(())
}

fn stored_as_bytes(stored: &StoredCreds) -> &[u8] {
    unsafe {
        core::slice::from_raw_parts(
            (stored as *const StoredCreds).cast::<u8>(),
            size_of::<StoredCreds>(),
        )
    }
}

fn stored_as_bytes_mut(stored: &mut StoredCreds) -> &mut [u8] {
    unsafe {
        core::slice::from_raw_parts_mut(
            (stored as *mut StoredCreds).cast::<u8>(),
            size_of::<StoredCreds>(),
        )
    }
}
