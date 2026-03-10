//! Device driver modules — organized by peripheral type.
//!
//! Each peripheral category (display, touch, buttons, etc.) is a folder
//! containing one module per specific hardware driver. Each driver is gated
//! behind its own feature flag.
//!
//! ```text
//! src/drivers/
//! ├── mod.rs              ← you are here
//! ├── display/
//! │   ├── mod.rs          ← display category gate
//! │   └── sh8601.rs       ← SH8601 AMOLED driver  (feature: display-sh8601)
//! ├── touch/
//! │   ├── mod.rs          ← touch category gate
//! │   └── ft3x68.rs       ← FT3x68 touch driver   (feature: touch-ft3x68)
//! └── buttons/
//!     └── mod.rs          ← buttons category gate (empty — ready for drivers)
//! ```
//!
//! # Build examples
//!
//! ```sh
//! cargo build                                          # plain vanilla
//! cargo build --features display-sh8601                # just the display
//! cargo build --features display-sh8601,touch-ft3x68   # display + touch
//! cargo build --features ws-1_8-amoled-touch-esp32s3   # full device profile
//! ```

pub mod display;
pub mod touch;
pub mod buttons;

/// Log a summary of all enabled peripheral drivers.
/// Call once at startup.
pub fn log_active_drivers() {
    log::info!("── Active peripheral drivers ──────────────────");

    #[cfg(feature = "base-esp32s3")]
    log::info!("  Base MCU     : ESP32-S3");

    #[cfg(feature = "display-sh8601")]
    log::info!("  Display      : SH8601 AMOLED (sh8601-rs)");

    #[cfg(feature = "touch-ft3x68")]
    log::info!("  Touch        : FT3x68 (ft3x68-rs)");

    #[cfg(not(any(
        feature = "display-sh8601",
        feature = "touch-ft3x68",
    )))]
    log::info!("  (none)");

    log::info!("───────────────────────────────────────────────");
}
