pub const TFT_WIDTH: u16 = 176;
pub const TFT_HEIGHT: u16 = 220;

// Power
pub const POWER_CTRL1: u8 = 0x10;
pub const POWER_CTRL2: u8 = 0x11;
pub const POWER_CTRL3: u8 = 0x12;
pub const POWER_CTRL4: u8 = 0x13;
pub const POWER_CTRL5: u8 = 0x14;
pub const VCI_RECYCLING: u8 = 0x15;

// Display control
pub const LCD_AC_DRIVING_CTRL: u8 = 0x02;
pub const ENTRY_MODE: u8 = 0x03;
pub const DISP_CTRL1: u8 = 0x07;
pub const BLANK_PERIOD_CTRL1: u8 = 0x08;
pub const FRAME_CYCLE_CTRL: u8 = 0x0B;
pub const INTERFACE_CTRL: u8 = 0x0C;
pub const OSC_CTRL: u8 = 0x0F;

// RAM / window
pub const RAM_ADDR_SET1: u8 = 0x20;
pub const RAM_ADDR_SET2: u8 = 0x21;
pub const HORIZONTAL_WINDOW_ADDR1: u8 = 0x36;
pub const HORIZONTAL_WINDOW_ADDR2: u8 = 0x37;
pub const VERTICAL_WINDOW_ADDR1: u8 = 0x38;
pub const VERTICAL_WINDOW_ADDR2: u8 = 0x39;

// Gate scan / scroll
pub const GATE_SCAN_CTRL: u8 = 0x30;
pub const VERTICAL_SCROLL_CTRL1: u8 = 0x31;
pub const VERTICAL_SCROLL_CTRL2: u8 = 0x32;
pub const VERTICAL_SCROLL_CTRL3: u8 = 0x33;
pub const PARTIAL_DRIVING_POS1: u8 = 0x34;
pub const PARTIAL_DRIVING_POS2: u8 = 0x35;

// Gamma
pub const GAMMA_CTRL1: u8 = 0x50;
pub const GAMMA_CTRL2: u8 = 0x51;
pub const GAMMA_CTRL3: u8 = 0x52;
pub const GAMMA_CTRL4: u8 = 0x53;
pub const GAMMA_CTRL5: u8 = 0x54;
pub const GAMMA_CTRL6: u8 = 0x55;
pub const GAMMA_CTRL7: u8 = 0x56;
pub const GAMMA_CTRL8: u8 = 0x57;
pub const GAMMA_CTRL9: u8 = 0x58;
pub const GAMMA_CTRL10: u8 = 0x59;

#[inline(always)]
pub const fn rgb565(r: u8, g: u8, b: u8) -> u16 {
    ((r as u16 & 0xF8) << 8) | ((g as u16 & 0xFC) << 3) | (b as u16 >> 3)
}
