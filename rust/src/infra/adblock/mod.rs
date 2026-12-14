//! Helpers around the `adblock` crate that are not service logic (docs/04 §3).

#[cfg(any(target_os = "ios", target_os = "macos", target_os = "linux"))]
pub mod content_rules;
pub mod cosmetic_cache;
pub mod domains;
pub mod kind;
pub mod popup;
pub mod resources;

/// Version of the `adblock` crate in Cargo.lock; `engine.dat` from another version is rebuilt
/// (ADR-04). `tests/adblock_version.rs` keeps it in sync with Cargo.lock.
pub const ADBLOCK_VERSION: &str = "0.13.5";
