//! SH8601 AMOLED display driver — ESP-IDF std implementation.
//!
//! Compiled only when the `display-sh8601` feature is enabled.
//!
//! Provides [`Ws18AmoledDriver`] (implementing [`sh8601_rs::ControllerInterface`])
//! and [`ResetDriver`] (implementing [`sh8601_rs::ResetInterface`]) on top of
//! the ESP-IDF SPI master and I2C drivers via raw `esp-idf-sys` calls.
//!
//! The Waveshare 1.8" AMOLED board drives the SH8601 over QSPI and uses an
//! I2C GPIO-expander (TCA9554PWR @ 0x20) for the display reset line.

pub use sh8601_rs::*;

use esp_idf_svc::hal::delay::FreeRtos;
use esp_idf_svc::hal::i2c::I2cDriver;
use esp_idf_svc::sys::*;

use core::ptr;

// ── QSPI protocol constants ────────────────────────────────────────
const QSPI_CONTROL_OPCODE: u8 = 0x02;
const QSPI_PIXEL_OPCODE: u8 = 0x32;
const CMD_RAMWR: u8 = 0x2C;
const CMD_RAMWRC: u8 = 0x3C;

/// Maximum bytes per DMA-backed SPI transfer.
/// Must be aligned to 4 bytes and within ESP-IDF DMA limits.
pub const DMA_CHUNK_SIZE: usize = 16380;

// ── ControllerInterface (QSPI via ESP-IDF SPI master) ──────────────

/// QSPI display interface backed by the ESP-IDF SPI master driver.
///
/// Owns the raw `spi_device_handle_t` obtained from `spi_bus_add_device`.
/// Maintains an internal DMA-capable bounce buffer so that pixel data
/// from PSRAM can be safely sent via SPI DMA.
pub struct Ws18AmoledDriver {
    handle: spi_device_handle_t,
    /// DMA-capable bounce buffer in internal SRAM.
    /// Allocated with `heap_caps_malloc(MALLOC_CAP_DMA)`.
    dma_buf: *mut u8,
}

// SAFETY: The ESP-IDF SPI master driver serialises access internally.
unsafe impl Send for Ws18AmoledDriver {}

impl Drop for Ws18AmoledDriver {
    fn drop(&mut self) {
        if !self.dma_buf.is_null() {
            unsafe { heap_caps_free(self.dma_buf as *mut _) };
        }
    }
}

impl Ws18AmoledDriver {
    /// Wrap an already-configured `spi_device_handle_t`.
    ///
    /// Allocates a DMA-safe bounce buffer in internal SRAM.
    ///
    /// # Safety
    /// The caller must ensure the handle is valid and that the SPI bus was
    /// initialised in quad (4-line) mode with DMA enabled.
    pub unsafe fn from_raw(handle: spi_device_handle_t) -> Self {
        let dma_buf = heap_caps_malloc(DMA_CHUNK_SIZE, MALLOC_CAP_DMA | MALLOC_CAP_INTERNAL)
            as *mut u8;
        assert!(!dma_buf.is_null(), "Failed to allocate DMA bounce buffer");
        Self { handle, dma_buf }
    }

    /// Execute one half-duplex SPI transaction.
    ///
    /// Command (8-bit) and address (24-bit) are always sent on a single line.
    /// When `quad_data` is true the data phase uses 4 lines (QOUT mode).
    fn half_duplex_write(
        &mut self,
        opcode: u8,
        addr_24: u32,
        data: &[u8],
        quad_data: bool,
    ) -> Result<(), EspError> {
        let mut flags: u32 = SPI_TRANS_VARIABLE_CMD | SPI_TRANS_VARIABLE_ADDR;

        if quad_data && !data.is_empty() {
            flags |= SPI_TRANS_MODE_QIO;
        }

        let tx_ptr: *const core::ffi::c_void = if data.is_empty() {
            ptr::null()
        } else if quad_data && data.len() <= DMA_CHUNK_SIZE {
            // Copy to DMA-safe internal SRAM buffer for pixel data
            // (framebuffer may be in PSRAM which some DMA channels can't access)
            unsafe { ptr::copy_nonoverlapping(data.as_ptr(), self.dma_buf, data.len()) };
            self.dma_buf as *const _
        } else {
            // Small control data (a few bytes) — fine from any memory
            data.as_ptr() as *const _
        };

        let mut t = spi_transaction_ext_t {
            base: spi_transaction_t {
                flags,
                cmd: opcode as u16,
                addr: addr_24 as u64,
                length: data.len() * 8,
                rxlength: 0,
                __bindgen_anon_1: spi_transaction_t__bindgen_ty_1 {
                    tx_buffer: tx_ptr,
                },
                __bindgen_anon_2: spi_transaction_t__bindgen_ty_2 {
                    rx_buffer: ptr::null_mut(),
                },
                ..Default::default()
            },
            command_bits: 8,
            address_bits: 24,
            dummy_bits: 0,
        };

        esp!(unsafe {
            spi_device_polling_transmit(self.handle, &mut t.base as *mut spi_transaction_t)
        })
    }
}

impl ControllerInterface for Ws18AmoledDriver {
    type Error = EspError;

    fn send_command(&mut self, cmd: u8) -> Result<(), Self::Error> {
        let addr = (cmd as u32) << 8;
        self.half_duplex_write(QSPI_CONTROL_OPCODE, addr, &[], false)
    }

    fn send_command_with_data(&mut self, cmd: u8, data: &[u8]) -> Result<(), Self::Error> {
        let addr = (cmd as u32) << 8;
        self.half_duplex_write(QSPI_CONTROL_OPCODE, addr, data, false)
    }

    fn send_pixels(&mut self, pixels: &[u8]) -> Result<(), Self::Error> {
        let ramwr_addr = (CMD_RAMWR as u32) << 8;
        let ramwrc_addr = (CMD_RAMWRC as u32) << 8;

        let total_chunks = (pixels.len() + DMA_CHUNK_SIZE - 1) / DMA_CHUNK_SIZE;
        log::debug!("send_pixels: {} bytes, {} chunks", pixels.len(), total_chunks);

        for (i, chunk) in pixels.chunks(DMA_CHUNK_SIZE).enumerate() {
            let addr = if i == 0 { ramwr_addr } else { ramwrc_addr };
            log::debug!("  chunk {}/{}: {} bytes", i + 1, total_chunks, chunk.len());
            self.half_duplex_write(QSPI_PIXEL_OPCODE, addr, chunk, true)?;
        }
        log::debug!("send_pixels: done");
        Ok(())
    }
}

// ── ResetInterface (I2C GPIO-expander) ─────────────────────────────

/// Reset driver using the TCA9554PWR I2C GPIO expander on the
/// Waveshare 1.8" AMOLED board (I2C address 0x20).
pub struct ResetDriver<'d> {
    i2c: I2cDriver<'d>,
}

impl<'d> ResetDriver<'d> {
    pub fn new(i2c: I2cDriver<'d>) -> Self {
        Self { i2c }
    }
}

impl ResetInterface for ResetDriver<'_> {
    type Error = EspError;

    fn reset(&mut self) -> Result<(), Self::Error> {
        const TIMEOUT: u32 = 1000; // milliseconds

        // TCA9554PWR register 0x03 = configuration, 0x01 = output port
        self.i2c.write(0x20, &[0x03, 0x00], TIMEOUT)?; // Configure as output
        self.i2c.write(0x20, &[0x01, 0b0000_0010], TIMEOUT)?; // Drive reset low
        FreeRtos::delay_ms(20);
        self.i2c.write(0x20, &[0x01, 0b0000_0111], TIMEOUT)?; // Drive reset high
        FreeRtos::delay_ms(150);
        Ok(())
    }
}
