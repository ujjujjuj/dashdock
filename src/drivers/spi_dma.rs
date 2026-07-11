/// Shared SPI DMA bus for multiple ILI9225 displays.
use core::cell::RefCell;
use core::convert::Infallible;

use embedded_hal::delay::DelayNs;
use esp_hal::{gpio::Output, spi::master::SpiDmaBus, Blocking};

// 16 KiB → ~5 DMA chunks per 77 KiB frame (vs ~76 at 1 KiB).
pub const DMA_BUF_BYTES: usize = 16 * 1024;
pub const DMA_TX_DESCRIPTOR_COUNT: usize = (DMA_BUF_BYTES + 4091) / 4092 + 1;
pub const DMA_RX_BUF_BYTES: usize = 4;
pub const DMA_RX_DESCRIPTOR_COUNT: usize = 1;
const DMA_STAGING_BYTES: usize = 4092;

const HORIZONTAL_WINDOW_ADDR1: u8 = 0x36;
const HORIZONTAL_WINDOW_ADDR2: u8 = 0x37;
const VERTICAL_WINDOW_ADDR1: u8 = 0x38;
const VERTICAL_WINDOW_ADDR2: u8 = 0x39;
const RAM_ADDR_SET1: u8 = 0x20;
const RAM_ADDR_SET2: u8 = 0x21;
const GRAM_DATA_REG: u16 = 0x0022;

pub trait DisplayBus {
    type Error: core::fmt::Debug;
    fn write_register(&mut self, reg: u8, value: u16) -> Result<(), Self::Error>;
    fn write_window_pixels_raw(
        &mut self,
        x0: u16,
        y0: u16,
        x1: u16,
        y1: u16,
        data: &[u8],
    ) -> Result<(), Self::Error>;
    fn reset(&mut self, delay: &mut impl DelayNs);
}

pub struct SharedSpiBus<'d> {
    spi: RefCell<SpiDmaBus<'d, Blocking>>,
    dc: RefCell<Output<'d>>,
    rst: RefCell<Output<'d>>,
    staging: RefCell<[u8; DMA_STAGING_BYTES]>,
}

impl<'d> SharedSpiBus<'d> {
    pub fn new(spi: SpiDmaBus<'d, Blocking>, dc: Output<'d>, rst: Output<'d>) -> Self {
        Self {
            spi: RefCell::new(spi),
            dc: RefCell::new(dc),
            rst: RefCell::new(rst),
            staging: RefCell::new([0; DMA_STAGING_BYTES]),
        }
    }

    pub(crate) fn cs_transaction<
        F: FnOnce(&mut SpiDmaBus<'d, Blocking>, &mut Output<'d>, &mut [u8]),
    >(
        &self,
        cs: &mut Output<'d>,
        f: F,
    ) {
        cs.set_low();
        f(
            &mut self.spi.borrow_mut(),
            &mut self.dc.borrow_mut(),
            &mut self.staging.borrow_mut()[..],
        );
        cs.set_high();
    }

    pub(crate) fn reset_all(&self, delay: &mut impl DelayNs) {
        let mut rst = self.rst.borrow_mut();
        rst.set_high();
        delay.delay_ms(10u32);
        rst.set_low();
        delay.delay_ms(20u32);
        rst.set_high();
        delay.delay_ms(150u32);
    }
}

pub struct SpiDmaDisplay<'d, 'bus> {
    bus: &'bus SharedSpiBus<'d>,
    cs: Output<'d>,
}

impl<'d, 'bus> SpiDmaDisplay<'d, 'bus> {
    pub fn new(bus: &'bus SharedSpiBus<'d>, cs: Output<'d>) -> Self {
        Self { bus, cs }
    }
}

#[inline]
fn wr_reg(spi: &mut SpiDmaBus<'_, Blocking>, dc: &mut Output<'_>, reg: u8, val: u16) {
    dc.set_low();
    spi.write(&(reg as u16).to_be_bytes()).ok();
    dc.set_high();
    spi.write(&val.to_be_bytes()).ok();
}

#[inline]
fn begin_gram(spi: &mut SpiDmaBus<'_, Blocking>, dc: &mut Output<'_>) {
    dc.set_low();
    spi.write(&GRAM_DATA_REG.to_be_bytes()).ok();
    dc.set_high();
}

#[inline]
fn dma_write_all(spi: &mut SpiDmaBus<'_, Blocking>, data: &[u8], staging: &mut [u8]) {
    let mut remaining = data;
    while !remaining.is_empty() {
        let n = remaining.len().min(staging.len());
        staging[..n].copy_from_slice(&remaining[..n]);
        spi.write(&staging[..n]).ok();
        remaining = &remaining[n..];
    }
}

impl<'d, 'bus> DisplayBus for SpiDmaDisplay<'d, 'bus> {
    type Error = Infallible;

    fn write_register(&mut self, reg: u8, value: u16) -> Result<(), Self::Error> {
        self.bus
            .cs_transaction(&mut self.cs, |spi, dc, _| wr_reg(spi, dc, reg, value));
        Ok(())
    }

    fn write_window_pixels_raw(
        &mut self,
        x0: u16,
        y0: u16,
        x1: u16,
        y1: u16,
        data: &[u8],
    ) -> Result<(), Self::Error> {
        if data.is_empty() {
            return Ok(());
        }

        self.bus.cs_transaction(&mut self.cs, |spi, dc, staging| {
            wr_reg(spi, dc, HORIZONTAL_WINDOW_ADDR1, x1);
            wr_reg(spi, dc, HORIZONTAL_WINDOW_ADDR2, x0);
            wr_reg(spi, dc, VERTICAL_WINDOW_ADDR1, y1);
            wr_reg(spi, dc, VERTICAL_WINDOW_ADDR2, y0);
            wr_reg(spi, dc, RAM_ADDR_SET1, x0);
            wr_reg(spi, dc, RAM_ADDR_SET2, y0);
            begin_gram(spi, dc);
            dma_write_all(spi, data, staging);
        });
        Ok(())
    }

    fn reset(&mut self, delay: &mut impl DelayNs) {
        self.bus.reset_all(delay);
    }
}

#[macro_export]
macro_rules! make_dma_buffers {
    () => {{
        use esp_hal::dma::{DmaDescriptor, DmaRxBuf, DmaTxBuf};
        use $crate::drivers::spi_dma::{
            DMA_BUF_BYTES, DMA_RX_BUF_BYTES, DMA_RX_DESCRIPTOR_COUNT, DMA_TX_DESCRIPTOR_COUNT,
        };

        static TX_BUFFER: static_cell::StaticCell<[u8; DMA_BUF_BYTES]> =
            static_cell::StaticCell::new();
        static TX_DESCRIPTORS: static_cell::StaticCell<[DmaDescriptor; DMA_TX_DESCRIPTOR_COUNT]> =
            static_cell::StaticCell::new();
        static RX_BUFFER: static_cell::StaticCell<[u8; DMA_RX_BUF_BYTES]> =
            static_cell::StaticCell::new();
        static RX_DESCRIPTORS: static_cell::StaticCell<[DmaDescriptor; DMA_RX_DESCRIPTOR_COUNT]> =
            static_cell::StaticCell::new();

        let tx_buf = DmaTxBuf::new(
            TX_DESCRIPTORS.init_with(|| [DmaDescriptor::EMPTY; DMA_TX_DESCRIPTOR_COUNT]),
            TX_BUFFER.init_with(|| [0; DMA_BUF_BYTES]),
        )
        .expect("DmaTxBuf init failed");
        let rx_buf = DmaRxBuf::new(
            RX_DESCRIPTORS.init_with(|| [DmaDescriptor::EMPTY; DMA_RX_DESCRIPTOR_COUNT]),
            RX_BUFFER.init_with(|| [0; DMA_RX_BUF_BYTES]),
        )
        .expect("DmaRxBuf init failed");
        (tx_buf, rx_buf)
    }};
}
