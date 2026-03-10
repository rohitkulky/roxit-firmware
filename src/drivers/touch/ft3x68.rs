//! FT3x68 capacitive touch driver.
//!
//! Compiled only when the `touch-ft3x68` feature is enabled.
//!
//! Re-exports the [`ft3x68_rs`] crate for use throughout the application:
//!
//! ```rust
//! use crate::drivers::touch::ft3x68;
//! ```

pub use ft3x68_rs::*;
