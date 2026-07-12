//! `storage` partition layout — WiFi creds, device id, config cache.

use embedded_storage::nor_flash::NorFlash;
use embedded_storage::{ReadStorage, Storage};
use esp_bootloader_esp_idf::partitions;
use esp_storage::FlashStorage;

pub const STORAGE_SUBTYPE: u8 = 0x82;
pub const SECTOR_SIZE: u32 = 0x1000;

/// WiFi credentials blob (sector 0).
pub const WIFI_OFFSET: u32 = 0;
/// Random device id (sector 1).
pub const DEVICE_ID_OFFSET: u32 = SECTOR_SIZE;
/// Cached `device.json` (sector 2+).
pub const CONFIG_OFFSET: u32 = SECTOR_SIZE * 2;

pub fn storage_offset(flash: &mut FlashStorage) -> Option<u32> {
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

pub fn erase_sector(flash: &mut FlashStorage, abs_offset: u32) -> Result<(), &'static str> {
    let base = storage_offset(flash).ok_or("storage partition missing")?;
    let sector = base + (abs_offset & !0xFFF);
    NorFlash::erase(flash, sector, sector + SECTOR_SIZE)
        .map_err(|_| "erase failed")
}

pub fn write_at(
    flash: &mut FlashStorage,
    rel_offset: u32,
    data: &[u8],
) -> Result<(), &'static str> {
    let base = storage_offset(flash).ok_or("storage partition missing")?;
    let abs = base + rel_offset;
    let sector = abs & !0xFFF;
    NorFlash::erase(flash, sector, sector + SECTOR_SIZE)
        .map_err(|_| "erase failed")?;
    Storage::write(flash, abs, data).map_err(|_| "write failed")
}

pub fn read_at(flash: &mut FlashStorage, rel_offset: u32, buf: &mut [u8]) -> Result<(), &'static str> {
    let base = storage_offset(flash).ok_or("storage partition missing")?;
    ReadStorage::read(flash, base + rel_offset, buf).map_err(|_| "read failed")
}
