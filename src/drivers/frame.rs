//! Tiled RGB565 render storage (big-endian wire format).

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, Ordering};

use crate::drivers::ili9225::commands::{TFT_HEIGHT, TFT_WIDTH};

pub const FRAME_WIDTH: usize = TFT_WIDTH as usize;
pub const FRAME_HEIGHT: usize = TFT_HEIGHT as usize;
pub const FRAME_BYTES: usize = FRAME_WIDTH * FRAME_HEIGHT * 2;
pub const TILE_HEIGHT: usize = 16;
pub const TILE_BYTES: usize = FRAME_WIDTH * TILE_HEIGHT * 2;

/// One horizontal RGB565 render tile in big-endian wire order.
pub struct FrameBuffer {
    pub data: [u8; TILE_BYTES],
}

struct FrameStore {
    borrowed: AtomicBool,
    frame: UnsafeCell<FrameBuffer>,
}

// Access to the frame is serialized by `borrowed`; callers can only access it
// through `with_ui_frame`.
unsafe impl Sync for FrameStore {}

impl FrameStore {
    const fn new() -> Self {
        Self {
            borrowed: AtomicBool::new(false),
            frame: UnsafeCell::new(FrameBuffer::new()),
        }
    }
}

static UI_FRAME: FrameStore = FrameStore::new();

/// Small internal render tile reused for every horizontal screen band.
pub fn init_ui_frame() {
    log::info!(
        "ui tile: {} KiB static internal RAM",
        core::mem::size_of::<FrameBuffer>() / 1024,
    );
}

pub fn with_ui_frame<R>(f: impl FnOnce(&mut FrameBuffer) -> R) -> R {
    if UI_FRAME.borrowed.swap(true, Ordering::Acquire) {
        panic!("nested UI frame borrow");
    }

    struct BorrowGuard;
    impl Drop for BorrowGuard {
        fn drop(&mut self) {
            UI_FRAME.borrowed.store(false, Ordering::Release);
        }
    }

    let _guard = BorrowGuard;
    unsafe { f(&mut *UI_FRAME.frame.get()) }
}

impl FrameBuffer {
    pub const fn new() -> Self {
        Self {
            data: [0u8; TILE_BYTES],
        }
    }
}
