//! Public core API (docs/03 §6), called by `platform::dispatch` and the typed JNI functions
//! (ADR-25). Thin: validate, delegate to `app`, map errors. Everything runs on the caller's
//! thread; the hot functions (adblock checks, omnibox classification) stay under 1 ms with no
//! I/O, the rest are called off the UI thread.

pub mod adblock;
pub mod backup;
pub mod bookmarks;
pub mod capture;
pub mod downloads;
pub mod dto;
pub mod filters;
pub mod history;
pub mod init;
pub mod omnibox;
pub mod profiles;
pub mod reader;
pub mod scripts;
pub mod settings;
pub mod sites;
