//! Boot / heap diagnostics for serial debugging.

use core::cell::RefCell;

use critical_section::Mutex;
use enumset::EnumSet;
use esp_alloc::{MemoryCapability, HEAP};
use esp_hal::time::Instant;

use super::alloc_policy;

static BOOT: Mutex<RefCell<Option<Instant>>> = Mutex::new(RefCell::new(None));

pub fn mark_boot() {
    critical_section::with(|cs| {
        let mut boot = BOOT.borrow_ref_mut(cs);
        if boot.is_none() {
            *boot = Some(Instant::now());
        }
    });
}

fn boot_ms() -> u64 {
    critical_section::with(|cs| {
        BOOT.borrow_ref(cs)
            .map(|boot| boot.elapsed().as_millis())
            .unwrap_or(0)
    })
}

pub fn log_phase(phase: &str) {
    log::info!("[boot +{}ms] {}", boot_ms(), phase);
}

pub fn log_heap(tag: &str) {
    let stats = HEAP.stats();
    let internal_free = HEAP.free_caps(EnumSet::from(MemoryCapability::Internal));
    log::info!(
        "heap [{} +{}ms]: used {} KiB / {} KiB (internal free {} KiB, psram free {} KiB)",
        tag,
        boot_ms(),
        stats.current_usage / 1024,
        stats.size / 1024,
        internal_free / 1024,
        alloc_policy::psram_free() / 1024,
    );
    for (i, region) in stats.region_stats.iter().enumerate() {
        if let Some(r) = region {
            let cap = if r.capabilities.contains(MemoryCapability::Internal) {
                "internal"
            } else if r.capabilities.contains(MemoryCapability::External) {
                "psram"
            } else {
                "?"
            };
            log::info!(
                "  heap region {} ({}): used {} KiB, free {} KiB",
                i,
                cap,
                r.used / 1024,
                r.free / 1024
            );
        }
    }
    log::info!(
        "  heap peak {} KiB, total alloc {} KiB, total freed {} KiB; psram used {} KiB",
        stats.max_usage / 1024,
        stats.total_allocated / 1024,
        stats.total_freed / 1024,
        alloc_policy::psram_used() / 1024,
    );
}
