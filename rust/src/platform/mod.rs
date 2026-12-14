//! Platform entry points (docs/01 §3, ADR-25).

pub mod dispatch;

#[cfg(target_os = "android")]
pub mod android;

#[cfg(any(target_os = "ios", target_os = "macos"))]
pub mod apple;
