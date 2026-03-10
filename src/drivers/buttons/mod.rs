//! Button / input drivers.
//!
//! Each button hardware variant gets its own module file in this folder,
//! gated behind a feature flag. Add new button drivers by creating a new
//! file and a corresponding `#[cfg(feature = "buttons-<name>")]` gate.
//!
//! No button drivers are registered yet — this folder is ready for future use.
