//! Display drivers.
//!
//! Each display hardware variant gets its own module file in this folder,
//! gated behind a feature flag. Add new displays by creating a new file
//! and a corresponding `#[cfg(feature = "display-<name>")]` gate.

#[cfg(feature = "display-sh8601")]
pub mod sh8601;
