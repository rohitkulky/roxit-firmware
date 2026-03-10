//! Touch drivers.
//!
//! Each touch hardware variant gets its own module file in this folder,
//! gated behind a feature flag. Add new touch controllers by creating a
//! new file and a corresponding `#[cfg(feature = "touch-<name>")]` gate.

#[cfg(feature = "touch-ft3x68")]
pub mod ft3x68;
