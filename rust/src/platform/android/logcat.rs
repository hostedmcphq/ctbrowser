//! `log` records to logcat under the tag `ct_core`, through the NDK's `liblog` (no crate needed).
//! Info and above; set once from `initCore`.

use std::ffi::{c_char, c_int, CString};

use log::{Level, LevelFilter, Metadata, Record};

#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(prio: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

struct Logcat;

impl log::Log for Logcat {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= Level::Info
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        // android/log.h: ERROR 6, WARN 5, INFO 4, DEBUG 3, VERBOSE 2.
        let priority = match record.level() {
            Level::Error => 6,
            Level::Warn => 5,
            Level::Info => 4,
            Level::Debug => 3,
            Level::Trace => 2,
        };
        let text = format!("{}", record.args()).replace('\0', " ");
        if let Ok(text) = CString::new(text) {
            // SAFETY: both pointers are valid NUL-terminated strings for the duration of the call.
            unsafe { __android_log_write(priority, c"ct_core".as_ptr(), text.as_ptr()) };
        }
    }

    fn flush(&self) {}
}

static LOGGER: Logcat = Logcat;

pub(super) fn init() {
    if log::set_logger(&LOGGER).is_ok() {
        log::set_max_level(LevelFilter::Info);
    }
}
