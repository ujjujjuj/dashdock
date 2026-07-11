pub mod commands;
pub mod rotation;

use commands::*;
use embedded_hal::delay::DelayNs;
pub use rotation::Rotation;

use crate::drivers::spi_dma::DisplayBus;

pub struct Ili9225<B: DisplayBus> {
    bus: B,
    rotation: Rotation,
    width: u16,
    height: u16,
}

impl<B: DisplayBus> Ili9225<B> {
    pub fn new(bus: B) -> Self {
        Self {
            bus,
            rotation: Rotation::Portrait,
            width: TFT_WIDTH,
            height: TFT_HEIGHT,
        }
    }

    pub fn reset(&mut self, delay: &mut impl DelayNs) {
        self.bus.reset(delay);
    }

    pub fn init_registers(&mut self, delay: &mut impl DelayNs) {
        self.wr(POWER_CTRL1, 0x0000);
        self.wr(POWER_CTRL2, 0x0000);
        self.wr(POWER_CTRL3, 0x0000);
        self.wr(POWER_CTRL4, 0x0000);
        self.wr(POWER_CTRL5, 0x0000);
        delay.delay_ms(40);

        self.wr(POWER_CTRL2, 0x0018);
        self.wr(POWER_CTRL3, 0x6121);
        self.wr(POWER_CTRL4, 0x006F);
        self.wr(POWER_CTRL5, 0x495F);
        self.wr(POWER_CTRL1, 0x0800);
        delay.delay_ms(10);

        self.wr(POWER_CTRL2, 0x103B);
        delay.delay_ms(50);

        self.wr(LCD_AC_DRIVING_CTRL, 0x0100);
        self.wr(DISP_CTRL1, 0x0000);
        self.wr(BLANK_PERIOD_CTRL1, 0x0808);
        self.wr(FRAME_CYCLE_CTRL, 0x1100);
        self.wr(INTERFACE_CTRL, 0x0000);
        self.wr(OSC_CTRL, 0x0D01);
        self.wr(VCI_RECYCLING, 0x0020);

        self.wr(RAM_ADDR_SET1, 0x0000);
        self.wr(RAM_ADDR_SET2, 0x0000);

        self.wr(GATE_SCAN_CTRL, 0x0000);
        self.wr(VERTICAL_SCROLL_CTRL1, 0x00DB);
        self.wr(VERTICAL_SCROLL_CTRL2, 0x0000);
        self.wr(VERTICAL_SCROLL_CTRL3, 0x0000);
        self.wr(PARTIAL_DRIVING_POS1, 0x00DB);
        self.wr(PARTIAL_DRIVING_POS2, 0x0000);

        self.wr(HORIZONTAL_WINDOW_ADDR1, TFT_WIDTH - 1);
        self.wr(HORIZONTAL_WINDOW_ADDR2, 0x0000);
        self.wr(VERTICAL_WINDOW_ADDR1, TFT_HEIGHT - 1);
        self.wr(VERTICAL_WINDOW_ADDR2, 0x0000);

        self.wr(GAMMA_CTRL1, 0x0000);
        self.wr(GAMMA_CTRL2, 0x0808);
        self.wr(GAMMA_CTRL3, 0x080A);
        self.wr(GAMMA_CTRL4, 0x000A);
        self.wr(GAMMA_CTRL5, 0x0A08);
        self.wr(GAMMA_CTRL6, 0x0808);
        self.wr(GAMMA_CTRL7, 0x0000);
        self.wr(GAMMA_CTRL8, 0x0A00);
        self.wr(GAMMA_CTRL9, 0x0710);
        self.wr(GAMMA_CTRL10, 0x0710);

        self.wr(DISP_CTRL1, 0x0012);
        delay.delay_ms(50);
        // Display stays off until `display_on` after the first dark frame is in GRAM.
        self.apply_rotation();
    }

    /// Turn the panel on (call after filling GRAM to avoid a white flash).
    pub fn display_on(&mut self) {
        self.wr(DISP_CTRL1, 0x1017);
    }

    pub fn set_rotation(&mut self, rotation: Rotation) {
        self.rotation = rotation;
        self.apply_rotation();
    }

    pub fn rotation(&self) -> Rotation {
        self.rotation
    }

    fn apply_rotation(&mut self) {
        self.width = self.rotation.blit_width();
        self.height = self.rotation.blit_height();
        self.wr(ENTRY_MODE, self.rotation.entry_mode());
    }

    /// Blit a full frame (dimensions must match current rotation).
    pub fn blit_fullscreen(&mut self, data: &[u8]) {
        let expected = self.width as usize * self.height as usize * 2;
        if data.len() != expected {
            return;
        }
        self.bus
            .write_window_pixels_raw(0, 0, self.width - 1, self.height - 1, data)
            .ok();
    }

    pub fn blit_rows(&mut self, y: u16, data: &[u8]) {
        let row_bytes = self.width as usize * 2;
        if data.is_empty() || data.len() % row_bytes != 0 {
            return;
        }
        let rows = (data.len() / row_bytes) as u16;
        if y + rows > self.height {
            return;
        }
        self.bus
            .write_window_pixels_raw(0, y, self.width - 1, y + rows - 1, data)
            .ok();
    }

    #[inline]
    fn wr(&mut self, reg: u8, val: u16) {
        self.bus.write_register(reg, val).unwrap_or_else(|e| {
            panic!("ILI9225 register write failed: {:?}", e);
        });
    }
}
