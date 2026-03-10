use sh8601_rs::{ColorMode, DisplaySize, Sh8601Driver, framebuffer_size};

use embedded_graphics::{
    mono_font::MonoTextStyle,
    pixelcolor::Rgb888,
    prelude::*,
    text::Text,
};
use profont::PROFONT_24_POINT;

use esp_idf_svc::hal::{
    delay::FreeRtos,
    i2c::{I2cConfig, I2cDriver},
    peripherals::Peripherals,
    units::FromValueType,
};

use esp_idf_hal::delay::Ets;

use esp_idf_svc::sys::*;

use core::ptr;

mod drivers;
use drivers::display::sh8601::{DMA_CHUNK_SIZE, ResetDriver, Ws18AmoledDriver};

fn main() -> anyhow::Result<()> {
    // Bind the log crate to the ESP Logging framework (DEBUG level for our crate)
    esp_idf_svc::log::EspLogger::initialize_default();
    log::set_max_level(log::LevelFilter::Debug);
    log::info!("Starting roxit-fw…");

    let peripherals = Peripherals::take()?;

    // ── I2C for the TCA9554PWR GPIO-expander (display reset) ────────
    let i2c = I2cDriver::new(
        peripherals.i2c0,
        peripherals.pins.gpio15, // SDA
        peripherals.pins.gpio14, // SCL
        &I2cConfig::new().baudrate(400_u32.kHz().into()),
    )?;

    let reset = ResetDriver::new(i2c);

    // ── QSPI bus + device via raw esp-idf-sys ───────────────────────
    // ESP-IDF SPI master driver gives us the command/address/data phase
    // control required by the SH8601 QSPI protocol.
    let spi_handle = unsafe { init_qspi_device()? };
    let ws_driver = unsafe { Ws18AmoledDriver::from_raw(spi_handle) };

    // ── Display initialisation ──────────────────────────────────────
    const DISPLAY_SIZE: DisplaySize = DisplaySize::new(368, 448);
    const FB_SIZE: usize = framebuffer_size(DISPLAY_SIZE, ColorMode::Rgb888);

    log::info!("Initializing SH8601 Display…");
    let mut display = Sh8601Driver::new_heap::<_, FB_SIZE>(
        ws_driver,
        reset,
        ColorMode::Rgb888,
        DISPLAY_SIZE,
        FreeRtos,
    )
    .map_err(|e| anyhow::anyhow!("Display init failed: {:?}", e))?;

    log::info!("Display initialized successfully.");

    // ── DVD-style bouncing text ─────────────────────────────────────
    let text = "ROXIT.IO";

    // Approximate text bounding box for PROFONT_24_POINT (~14px wide × 26px tall per char)
    let text_w = text.len() as i32 * 14;
    let text_h = 26_i32;
    let screen_w = DISPLAY_SIZE.width as i32;
    let screen_h = DISPLAY_SIZE.height as i32;

    // Starting position and velocity (fast movement for smooth 60 fps)
    let mut x: i32 = 20;
    let mut y: i32 = 40;
    let mut dx: i32 = 5;
    let mut dy: i32 = 3;

    // Cycle through colours on each bounce
    let colours = [
        Rgb888::WHITE,
        Rgb888::new(255, 0, 100),   // pink
        Rgb888::new(0, 255, 100),   // green
        Rgb888::new(100, 100, 255), // blue
        Rgb888::YELLOW,
        Rgb888::CYAN,
        Rgb888::new(255, 128, 0),   // orange
    ];
    let mut colour_idx: usize = 0;

    log::info!("Entering DVD bounce loop (text {}×{}px, screen {}×{}px)",
        text_w, text_h, screen_w, screen_h);

    loop {
        // Draw
        let character_style = MonoTextStyle::new(&PROFONT_24_POINT, colours[colour_idx]);
        Text::new(text, Point::new(x, y + text_h), character_style)
            .draw(&mut display)
            .unwrap();

        if let Err(e) = display.flush() {
            log::error!("[bounce] flush error: {:?}", e);
        }

        // Clear for next frame
        display.clear(Rgb888::BLACK).unwrap();

        // Move
        x += dx;
        y += dy;

        // Bounce off edges and change colour
        if x + text_w >= screen_w || x <= 0 {
            dx = -dx;
            x = x.clamp(0, screen_w - text_w);
            colour_idx = (colour_idx + 1) % colours.len();
        }
        if y + text_h >= screen_h || y <= 0 {
            dy = -dy;
            y = y.clamp(0, screen_h - text_h);
            colour_idx = (colour_idx + 1) % colours.len();
        }
    }
}

// ── Raw ESP-IDF SPI bus + device setup for QSPI ────────────────────
/// Initialise SPI2 (HSPI) in quad mode with DMA and return a device handle
/// configured for half-duplex QSPI transactions.
///
/// Pin mapping (Waveshare ESP32-S3 1.8" AMOLED):
///   SCLK → GPIO11,  SIO0 → GPIO4,  SIO1 → GPIO5,
///   SIO2 → GPIO6,   SIO3 → GPIO7,  CS   → GPIO12
unsafe fn init_qspi_device() -> anyhow::Result<spi_device_handle_t> {
    // Bus configuration — quad I/O (ESP-IDF v5.x layout)
    let bus_cfg = spi_bus_config_t {
        flags: SPICOMMON_BUSFLAG_MASTER | SPICOMMON_BUSFLAG_QUAD,
        sclk_io_num: 11,
        __bindgen_anon_1: spi_bus_config_t__bindgen_ty_1 { mosi_io_num: 4 },
        __bindgen_anon_2: spi_bus_config_t__bindgen_ty_2 { miso_io_num: 5 },
        __bindgen_anon_3: spi_bus_config_t__bindgen_ty_3 { quadwp_io_num: 6 },
        __bindgen_anon_4: spi_bus_config_t__bindgen_ty_4 { quadhd_io_num: 7 },
        data4_io_num: -1,
        data5_io_num: -1,
        data6_io_num: -1,
        data7_io_num: -1,
        max_transfer_sz: DMA_CHUNK_SIZE as i32,
        ..Default::default()
    };

    // Initialise the SPI bus with automatic DMA channel selection
    esp!(spi_bus_initialize(
        spi_host_device_t_SPI2_HOST,
        &bus_cfg,
        spi_common_dma_t_SPI_DMA_CH_AUTO,
    ))?;

    // Device configuration — half-duplex, 40 MHz, no dummy bits
    let dev_cfg = spi_device_interface_config_t {
        clock_speed_hz: 40_000_000,
        mode: 0,
        spics_io_num: 12,
        queue_size: 7,
        flags: SPI_DEVICE_HALFDUPLEX,
        ..Default::default()
    };

    let mut handle: spi_device_handle_t = ptr::null_mut();
    esp!(spi_bus_add_device(
        spi_host_device_t_SPI2_HOST,
        &dev_cfg,
        &mut handle,
    ))?;

    Ok(handle)
}
