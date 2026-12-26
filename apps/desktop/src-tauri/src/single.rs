//! One app per data folder on Windows and Linux (docs/superpowers/specs/2026-12-26-desktop-msstore-snap-design.md):
//! a later start hands its addresses to the app that runs, which opens them in new tabs and comes
//! to the front, and the later start exits. Without it every start is a second full app on the
//! same profile, which restores the session again and writes the same files. macOS needs none of
//! this: the system keeps one app and sends links to it (`RunEvent::Opened`).
//!
//! Windows: a named pipe; the first app creates it with FILE_FLAG_FIRST_PIPE_INSTANCE, which a
//! later start cannot. Linux: a Unix socket, 0600, in `$XDG_RUNTIME_DIR` (a socket path holds at
//! most 108 bytes, and a snap's data folder is long), else in the data folder.
// macOS keeps none of this but the hand-over's no-op; the message format stays tested there too.
#![cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]

use std::path::Path;
use std::sync::Mutex;

use tauri::{AppHandle, Manager};

use crate::tabs::Tabs;

/// A message longer than this is not read.
const MAX_LINE: usize = 64 * 1024;
/// Addresses taken from one message.
const MAX_URLS: usize = 100;

/// What a start found.
enum Claim {
    /// Another app runs and took the addresses.
    HandedOver,
    /// This is the first app; it serves later starts on this.
    First(Listener),
    /// Neither (the system refused both): this app runs on its own.
    Alone,
}

#[cfg(target_os = "linux")]
type Listener = std::os::unix::net::UnixListener;
#[cfg(windows)]
type Listener = imp::Pipe;
#[cfg(not(any(windows, target_os = "linux")))]
type Listener = ();

/// The first app's listener, from `hand_over` until `listen` takes it.
static FIRST: Mutex<Option<Listener>> = Mutex::new(None);

/// 16 hex digits of FNV-1a 64 over the path's UTF-8 bytes: the same for a folder in every build,
/// unlike `DefaultHasher`.
fn name_hash(path: &Path) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in path.to_string_lossy().as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn encode(urls: &[String]) -> String {
    serde_json::json!({ "urls": urls }).to_string()
}

fn decode(line: &str) -> Vec<String> {
    if line.len() > MAX_LINE {
        return Vec::new();
    }
    serde_json::from_str::<serde_json::Value>(line)
        .ok()
        .and_then(|v| v.get("urls").and_then(|u| u.as_array()).cloned())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|u| u.as_str().map(String::from))
        .take(MAX_URLS)
        .collect()
}

/// One message from a later start: a line of at most MAX_LINE bytes.
fn read_message(stream: impl std::io::Read) -> Vec<String> {
    use std::io::BufRead;
    let mut line = String::new();
    let mut reader = std::io::BufReader::new(stream.take(MAX_LINE as u64 + 1));
    match reader.read_line(&mut line) {
        Ok(_) => decode(line.trim_end()),
        Err(_) => Vec::new(),
    }
}

/// Whether a running app took `urls` (then this start exits with 0). Otherwise this is the first
/// app, and `listen` serves later starts. Before Tauri's first window.
pub fn hand_over(data: &Path, urls: &[String]) -> bool {
    #[cfg(target_os = "linux")]
    let claimed = claim(&imp::socket_path(data), urls);
    #[cfg(windows)]
    let claimed = claim(&imp::pipe_name(data), urls);
    #[cfg(not(any(windows, target_os = "linux")))]
    let claimed = {
        let _ = (data, urls);
        Claim::Alone
    };
    match claimed {
        Claim::HandedOver => true,
        Claim::First(listener) => {
            *FIRST.lock().unwrap() = Some(listener);
            false
        }
        Claim::Alone => false,
    }
}

/// The first app serves later starts on a thread of its own: their addresses open as new tabs,
/// then its window comes to the front.
pub fn listen(app: &AppHandle, data: &Path) {
    let _ = data;
    let Some(listener) = FIRST.lock().unwrap().take() else {
        return;
    };
    let app = app.clone();
    std::thread::spawn(move || imp::serve(listener, |urls| arrived(&app, urls)));
}

/// Addresses from a later start: new tabs (they wait while the session comes back), then the
/// focused window to the front.
fn arrived(app: &AppHandle, urls: Vec<String>) {
    crate::opened::open(app, urls);
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(w) = a.state::<Tabs>().focused() else {
            return;
        };
        if let Some(win) = a.get_window(&crate::window::label(w)) {
            let _ = win.unminimize();
            let _ = win.set_focus();
        }
    });
}

#[cfg(target_os = "linux")]
use imp::claim;

#[cfg(target_os = "linux")]
mod imp {
    use super::{Claim, encode, name_hash, read_message};
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    pub fn socket_path(data: &Path) -> PathBuf {
        match std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()) {
            Some(dir) => PathBuf::from(dir).join(format!("ctbrowser-{}.sock", name_hash(data))),
            None => data.join("instance.sock"),
        }
    }

    fn send(path: &Path, urls: &[String]) -> bool {
        UnixStream::connect(path)
            .and_then(|mut s| s.write_all(format!("{}\n", encode(urls)).as_bytes()))
            .is_ok()
    }

    pub(super) fn claim(path: &Path, urls: &[String]) -> Claim {
        if send(path, urls) {
            return Claim::HandedOver;
        }
        // Nobody listens: a socket left by a crashed app goes.
        let _ = std::fs::remove_file(path);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match UnixListener::bind(path) {
            Ok(listener) => {
                let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
                Claim::First(listener)
            }
            // Another start bound it a moment ago.
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
                for _ in 0..20 {
                    std::thread::sleep(Duration::from_millis(100));
                    if send(path, urls) {
                        return Claim::HandedOver;
                    }
                }
                Claim::Alone
            }
            Err(e) => {
                eprintln!("one app: {e}");
                Claim::Alone
            }
        }
    }

    pub(super) fn serve(listener: UnixListener, arrived: impl Fn(Vec<String>)) {
        for stream in listener.incoming().flatten() {
            arrived(read_message(stream));
        }
    }
}

#[cfg(windows)]
use imp::claim;

#[cfg(windows)]
mod imp {
    use super::{Claim, MAX_LINE, decode, encode, name_hash};
    use std::io::Write;
    use std::path::Path;
    use std::time::Duration;
    use windows::Win32::Foundation::{CloseHandle, ERROR_PIPE_CONNECTED, GetLastError, HANDLE};
    use windows::Win32::Storage::FileSystem::{
        FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_INBOUND, ReadFile,
    };
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
        PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
    };
    use windows_core::HSTRING;

    /// The first app's pipe instance.
    pub struct Pipe(HANDLE);
    // The handle is used by the serving thread only, after `listen` moves it there.
    unsafe impl Send for Pipe {}
    impl Drop for Pipe {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    pub fn pipe_name(data: &Path) -> String {
        format!(r"\\.\pipe\ctbrowser-{}", name_hash(data))
    }

    fn create(name: &str) -> Option<Pipe> {
        let mode = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
        let handle = unsafe {
            CreateNamedPipeW(
                &HSTRING::from(name),
                PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
                mode,
                1,
                0,
                MAX_LINE as u32,
                0,
                None,
            )
        };
        (!handle.is_invalid()).then_some(Pipe(handle))
    }

    /// The pipe is busy while the first app reads another start's message: try for 3 s.
    fn send(name: &str, urls: &[String]) -> bool {
        for _ in 0..30 {
            match std::fs::OpenOptions::new().write(true).open(name) {
                Ok(mut pipe) => {
                    return pipe
                        .write_all(format!("{}\n", encode(urls)).as_bytes())
                        .is_ok();
                }
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
        }
        false
    }

    pub(super) fn claim(name: &str, urls: &[String]) -> Claim {
        match create(name) {
            Some(pipe) => Claim::First(pipe),
            None if send(name, urls) => Claim::HandedOver,
            None => {
                eprintln!("one app: the pipe is neither free nor answering");
                Claim::Alone
            }
        }
    }

    /// One later start at a time: connect, read its line, let it go, wait for the next.
    pub(super) fn serve(pipe: Pipe, arrived: impl Fn(Vec<String>)) {
        loop {
            let connected = unsafe { ConnectNamedPipe(pipe.0, None) }.is_ok()
                || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
            if connected {
                arrived(read_line(&pipe));
            }
            unsafe {
                let _ = DisconnectNamedPipe(pipe.0);
            }
        }
    }

    fn read_line(pipe: &Pipe) -> Vec<String> {
        let mut bytes = Vec::new();
        let mut buf = [0u8; 4096];
        while bytes.len() <= MAX_LINE && !bytes.contains(&b'\n') {
            let mut read = 0u32;
            let ok = unsafe { ReadFile(pipe.0, Some(&mut buf), Some(&mut read), None) }.is_ok();
            if !ok || read == 0 {
                break;
            }
            bytes.extend_from_slice(&buf[..read as usize]);
        }
        let line = String::from_utf8_lossy(&bytes);
        decode(line.lines().next().unwrap_or_default())
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod imp {
    pub(super) fn serve(_: super::Listener, _: impl Fn(Vec<String>)) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "linux")]
    use std::path::PathBuf;

    #[test]
    fn a_message_carries_the_addresses_there_and_back() {
        let urls = vec![
            "https://a.example/".to_string(),
            "http://b.example/x?y=1".to_string(),
        ];
        assert_eq!(decode(&encode(&urls)), urls);
        assert!(decode("not json").is_empty());
        let many = vec!["https://c.example/".to_string(); 150];
        assert_eq!(decode(&encode(&many)).len(), 100);
        assert!(decode(&"x".repeat(70_000)).is_empty());
    }

    #[test]
    fn the_pipe_name_is_short_ascii_for_any_folder() {
        let a = name_hash(Path::new(
            r"C:\Users\Özil Ünal\AppData\Roaming\com.ctbrowser\prod",
        ));
        let b = name_hash(Path::new(
            r"C:\Users\other\AppData\Roaming\com.ctbrowser\prod",
        ));
        assert_eq!(a.len(), 16);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
        assert_eq!(
            a,
            name_hash(Path::new(
                r"C:\Users\Özil Ünal\AppData\Roaming\com.ctbrowser\prod"
            ))
        );
    }

    #[cfg(target_os = "linux")]
    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ct-single-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_later_start_hands_its_addresses_to_the_first() {
        let path = folder("later").join("instance.sock");
        let Claim::First(listener) = claim(&path, &[]) else {
            panic!("the first start listens")
        };
        let got = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            read_message(stream)
        });
        let urls = vec!["https://a.example/".to_string()];
        assert!(matches!(claim(&path, &urls), Claim::HandedOver));
        assert_eq!(got.join().unwrap(), urls);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_socket_a_crashed_app_left_is_taken_over() {
        let path = folder("crashed").join("instance.sock");
        drop(std::os::unix::net::UnixListener::bind(&path).unwrap());
        assert!(path.exists(), "the crashed app's socket is still there");
        assert!(matches!(
            claim(&path, &["https://a.example/".to_string()]),
            Claim::First(_)
        ));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn only_the_person_can_reach_the_socket() {
        use std::os::unix::fs::PermissionsExt;
        let path = folder("mode").join("instance.sock");
        let Claim::First(_listener) = claim(&path, &[]) else {
            panic!("the first start listens")
        };
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "mode {mode:o}");
    }
}
