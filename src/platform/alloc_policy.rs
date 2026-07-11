//! Heap policy: internal-first global allocations with explicit PSRAM access.

use core::alloc::{GlobalAlloc, Layout};
use core::ptr::NonNull;

use enumset::EnumSet;
use esp_alloc::{EspHeap, HeapRegion, MemoryCapability, HEAP};

/// PSRAM is deliberately separate from Rust's global allocator. This prevents
/// an internal allocation failure from silently placing atomic-backed objects
/// in external memory, where ESP32-S3 atomic instructions are unsupported.
static PSRAM_HEAP: EspHeap = EspHeap::empty();

pub fn init_psram(peripheral: &esp_hal::peripherals::PSRAM<'_>) {
    let (start, size) = esp_hal::psram::psram_raw_parts(peripheral);
    unsafe {
        PSRAM_HEAP.add_region(HeapRegion::new(
            start,
            size,
            EnumSet::from(MemoryCapability::External),
        ));
    }
}

pub fn internal_free() -> usize {
    HEAP.free_caps(EnumSet::from(MemoryCapability::Internal))
}

pub fn psram_free() -> usize {
    PSRAM_HEAP.free()
}

pub fn psram_used() -> usize {
    PSRAM_HEAP.used()
}

/// Owned byte storage allocated exclusively from PSRAM.
///
/// Keep this type restricted to plain bytes. Do not place atomics, mutexes, or
/// synchronization-backed framework objects inside it.
pub struct PsramBuffer {
    ptr: NonNull<u8>,
    len: usize,
}

impl PsramBuffer {
    pub fn new_zeroed(len: usize) -> Option<Self> {
        if len == 0 {
            return None;
        }
        let layout = Layout::from_size_align(len, 4).ok()?;
        let ptr =
            unsafe { PSRAM_HEAP.alloc_caps(EnumSet::from(MemoryCapability::External), layout) };
        let ptr = NonNull::new(ptr)?;
        unsafe {
            ptr.as_ptr().write_bytes(0, len);
        }
        Some(Self { ptr, len })
    }

    pub fn as_slice(&self) -> &[u8] {
        unsafe { core::slice::from_raw_parts(self.ptr.as_ptr(), self.len) }
    }

    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        unsafe { core::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.len) }
    }
}

impl Drop for PsramBuffer {
    fn drop(&mut self) {
        let layout = Layout::from_size_align(self.len, 4).unwrap();
        unsafe {
            GlobalAlloc::dealloc(&PSRAM_HEAP, self.ptr.as_ptr(), layout);
        }
    }
}

/// Exercise the external heap before any display GPIOs are configured.
///
/// PSRAM is available for large plain-data allocations. Atomic-backed objects
/// must remain internal on ESP32-S3.
pub fn smoke_test_psram() -> bool {
    const TEST_BYTES: usize = 64 * 1024;
    let Some(mut test) = PsramBuffer::new_zeroed(TEST_BYTES) else {
        log::error!("PSRAM smoke test: external allocation failed");
        return false;
    };

    for (i, byte) in test.as_mut_slice().iter_mut().enumerate() {
        *byte = (i as u8).wrapping_mul(37).wrapping_add(11);
    }
    for (i, byte) in test.as_slice().iter().enumerate() {
        let expected = (i as u8).wrapping_mul(37).wrapping_add(11);
        if *byte != expected {
            log::error!("PSRAM smoke test: mismatch at byte {}", i);
            return false;
        }
    }

    log::info!("PSRAM smoke test: 64 KiB read/write passed");
    true
}

pub fn log_policy() {
    log::info!(
        "alloc policy: global heap internal-only; explicit PSRAM bytes (internal free {} KiB, psram free {} KiB)",
        internal_free() / 1024,
        psram_free() / 1024,
    );
}
