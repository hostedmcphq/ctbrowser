//! JNI for Android (ADR-25): typed functions for hot paths and the JSON door to
//! `platform::dispatch` (`hot.rs`), and the logcat sink for `log` (`logcat.rs`).

mod hot;
mod logcat;
