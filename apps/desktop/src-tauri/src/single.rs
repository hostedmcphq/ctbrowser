//! One app per data folder on Windows and Linux (docs/superpowers/specs/2026-12-26-desktop-msstore-snap-design.md):
//! a later start hands its addresses to the app that runs, which opens them in new tabs and comes
//! to the front, and the later start exits. Without it every start is a second full app on the
//! same profile, which restores the session again and writes the same files. macOS needs none of
//! this: the system keeps one app and sends links to it (`RunEvent::Opened`).
//!
//! Windows: a named pipe the first app creates with FILE_FLAG_FIRST_PIPE_INSTANCE, which a later
//! start cannot; only its own user may open it, and a later start hands over only to a pipe its
//! own user serves (another account could make the pipe first). Linux: a Unix socket, 0600, in
//! `$XDG_RUNTIME_DIR` (a socket path holds at most 108 bytes, and a snap's data folder is long),
//! else in the data folder. A later start passes the launcher's activation token along, so a
//! Wayland session lets the window come to the front.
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
/// The longest activation token taken.
const MAX_TOKEN: usize = 256;

/// What a later start sends: its addresses, and the launcher's activation token (Linux).
#[derive(Debug, Default, PartialEq, Eq)]
struct Message {
    urls: Vec<String>,
    token: Option<String>,
}

/// What a start found.
enum Claim {
    /// Another app runs and took the addresses.
    HandedOver,
    /// This is the first app; it serves later starts on this.
    First(Listener),
    /// Neither (the system refused both, or the pipe is not this user's): this app runs on its own.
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

fn encode(m: &Message) -> String {
    serde_json::json!({ "urls": m.urls, "token": m.token }).to_string()
}

/// A token is one short word of visible ASCII; anything else is dropped.
fn token_ok(token: &str) -> bool {
    !token.is_empty() && token.len() <= MAX_TOKEN && token.bytes().all(|b| b.is_ascii_graphic())
}

fn decode(line: &str) -> Message {
    if line.len() > MAX_LINE {
        return Message::default();
    }
    let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
        return Message::default();
    };
    let urls = v
        .get("urls")
        .and_then(|u| u.as_array())
        .into_iter()
        .flatten()
        .filter_map(|u| u.as_str().map(String::from))
        .take(MAX_URLS)
        .collect();
    let token = v
        .get("token")
        .and_then(|t| t.as_str())
        .filter(|t| token_ok(t))
        .map(String::from);
    Message { urls, token }
}

/// One message from a later start: a line of at most MAX_LINE bytes.
// Windows reads its pipe with ReadFile (`imp::serve_one`).
#[cfg(not(windows))]
fn read_message(stream: impl std::io::Read) -> Message {
    use std::io::BufRead;
    let mut line = String::new();
    let mut reader = std::io::BufReader::new(stream.take(MAX_LINE as u64 + 1));
    match reader.read_line(&mut line) {
        Ok(_) => decode(line.trim_end()),
        Err(_) => Message::default(),
    }
}

/// Whether a running app took `urls` (then this start exits with 0). Otherwise this is the first
/// app, and `listen` serves later starts. Before Tauri's first window.
pub fn hand_over(data: &Path, urls: &[String]) -> bool {
    let message = Message {
        urls: urls.to_vec(),
        // What a launcher gives the app it starts (GLib: XDG_ACTIVATION_TOKEN, DESKTOP_STARTUP_ID).
        token: ["XDG_ACTIVATION_TOKEN", "DESKTOP_STARTUP_ID"]
            .iter()
            .find_map(|k| std::env::var(k).ok().filter(|t| token_ok(t))),
    };
    #[cfg(target_os = "linux")]
    let claimed = claim(&imp::socket_path(data), &message);
    #[cfg(windows)]
    let claimed = claim(&imp::pipe_name(data), &message);
    #[cfg(not(any(windows, target_os = "linux")))]
    let claimed = {
        let _ = (data, &message);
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

/// Ends a start that handed over. On Linux at once: GTK's threads run by now, and the exit handlers
/// that `std::process::exit` runs beside them can crash the process.
pub fn leave() -> ! {
    #[cfg(target_os = "linux")]
    {
        unsafe extern "C" {
            fn _exit(status: std::ffi::c_int) -> !;
        }
        // SAFETY: `_exit` takes any status and never returns; nothing here is left to be written.
        unsafe { _exit(0) }
    }
    #[cfg(not(target_os = "linux"))]
    std::process::exit(0)
}

/// The first app serves later starts on a thread of its own: their addresses open as new tabs,
/// then its window comes to the front.
pub fn listen(app: &AppHandle, data: &Path) {
    let _ = data;
    let Some(listener) = FIRST.lock().unwrap().take() else {
        return;
    };
    let app = app.clone();
    std::thread::spawn(move || imp::serve(listener, |m| arrived(&app, m)));
}

/// Addresses from a later start: new tabs (they wait while the session comes back), then the
/// focused window to the front, with the later start's activation token on Linux.
fn arrived(app: &AppHandle, m: Message) {
    crate::opened::open(app, m.urls);
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(w) = a.state::<Tabs>().focused() else {
            return;
        };
        let Some(win) = a.get_window(&crate::window::label(w)) else {
            return;
        };
        let _ = win.unminimize();
        #[cfg(target_os = "linux")]
        if let (Some(token), Ok(gtk)) = (&m.token, win.gtk_window()) {
            use gtk::prelude::GtkWindowExt;
            // GTK hands the token to the compositor with present (xdg-activation, startup-id).
            gtk.set_startup_id(token);
            gtk.present();
            return;
        }
        let _ = &m.token;
        let _ = win.set_focus();
    });
}

#[cfg(target_os = "linux")]
use imp::claim;

#[cfg(target_os = "linux")]
mod imp {
    use super::{Claim, Message, encode, name_hash, read_message};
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

    fn send(path: &Path, m: &Message) -> bool {
        UnixStream::connect(path)
            .and_then(|mut s| s.write_all(format!("{}\n", encode(m)).as_bytes()))
            .is_ok()
    }

    pub(super) fn claim(path: &Path, m: &Message) -> Claim {
        if send(path, m) {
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
                    if send(path, m) {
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

    pub(super) fn serve(listener: UnixListener, arrived: impl Fn(Message)) {
        for stream in listener.incoming().flatten() {
            arrived(read_message(stream));
        }
    }
}

#[cfg(windows)]
use imp::claim;

#[cfg(windows)]
mod imp {
    use super::{Claim, MAX_LINE, Message, decode, encode, name_hash};
    use std::io::Write;
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;
    use std::time::Duration;
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_NO_DATA, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, LocalFree,
    };
    use windows::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        SDDL_REVISION_1,
    };
    use windows::Win32::Security::{
        EqualSid, GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY,
        TOKEN_USER, TokenUser,
    };
    use windows::Win32::Storage::FileSystem::{
        FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_INBOUND, ReadFile,
    };
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeServerProcessId,
        PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
    };
    use windows::Win32::System::Threading::{
        GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_core::{HSTRING, PWSTR};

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

    /// The user a process runs as, as its token's user SID (owned bytes).
    fn user_of(process: HANDLE) -> Option<Vec<u8>> {
        unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()?;
            let mut size = 0u32;
            let _ = GetTokenInformation(token, TokenUser, None, 0, &mut size);
            let mut buf = vec![0u8; size as usize];
            let got = GetTokenInformation(
                token,
                TokenUser,
                Some(buf.as_mut_ptr().cast()),
                size,
                &mut size,
            );
            let _ = CloseHandle(token);
            got.ok()?;
            Some(buf)
        }
    }

    fn sid_of(user: &[u8]) -> windows::Win32::Security::PSID {
        unsafe { (*(user.as_ptr() as *const TOKEN_USER)).User.Sid }
    }

    /// Whether the app serving the pipe `pipe` runs as this user.
    fn served_by_me(pipe: HANDLE) -> bool {
        unsafe {
            let mut pid = 0u32;
            if GetNamedPipeServerProcessId(pipe, &mut pid).is_err() {
                return false;
            }
            let Ok(server) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return false;
            };
            let theirs = user_of(server);
            let _ = CloseHandle(server);
            match (theirs, user_of(GetCurrentProcess())) {
                (Some(t), Some(m)) => EqualSid(sid_of(&t), sid_of(&m)).is_ok(),
                _ => false,
            }
        }
    }

    /// The pipe, which only this user may open (its DACL).
    fn create(name: &str) -> Option<Pipe> {
        let mode = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
        unsafe {
            let me = user_of(GetCurrentProcess())?;
            let mut sid_text = PWSTR::null();
            ConvertSidToStringSidW(sid_of(&me), &mut sid_text).ok()?;
            let sddl = format!("D:P(A;;GA;;;{})", sid_text.to_string().unwrap_or_default());
            let _ = LocalFree(Some(HLOCAL(sid_text.0.cast())));
            let mut sd = PSECURITY_DESCRIPTOR::default();
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &HSTRING::from(sddl),
                SDDL_REVISION_1,
                &mut sd,
                None,
            )
            .ok()?;
            let attributes = SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: sd.0,
                bInheritHandle: false.into(),
            };
            let handle = CreateNamedPipeW(
                &HSTRING::from(name),
                PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
                mode,
                1,
                0,
                MAX_LINE as u32,
                0,
                Some(&attributes),
            );
            let _ = LocalFree(Some(HLOCAL(sd.0)));
            (!handle.is_invalid()).then_some(Pipe(handle))
        }
    }

    /// What became of a later start's message.
    enum Sent {
        Delivered,
        /// The pipe is served by another user: nothing is sent there.
        NotMine,
        NoAnswer,
    }

    /// The pipe is busy while the first app reads another start's message: try for 3 s.
    fn send(name: &str, m: &Message) -> Sent {
        for _ in 0..30 {
            match std::fs::OpenOptions::new().write(true).open(name) {
                Ok(mut pipe) => {
                    if !served_by_me(HANDLE(pipe.as_raw_handle())) {
                        return Sent::NotMine;
                    }
                    return match pipe.write_all(format!("{}\n", encode(m)).as_bytes()) {
                        Ok(()) => Sent::Delivered,
                        Err(_) => Sent::NoAnswer,
                    };
                }
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
        }
        Sent::NoAnswer
    }

    pub(super) fn claim(name: &str, m: &Message) -> Claim {
        if let Some(pipe) = create(name) {
            return Claim::First(pipe);
        }
        match send(name, m) {
            Sent::Delivered => Claim::HandedOver,
            Sent::NotMine => {
                eprintln!("one app: the pipe belongs to another user; this app runs on its own");
                Claim::Alone
            }
            Sent::NoAnswer => {
                eprintln!("one app: the pipe is neither free nor answering");
                Claim::Alone
            }
        }
    }

    /// One later start: wait for it, read its line, let it go. A start that wrote and closed
    /// before this waited (ERROR_NO_DATA) or connected first (ERROR_PIPE_CONNECTED) is read too.
    pub(super) fn serve_one(pipe: &Pipe) -> Option<Message> {
        let connected = match unsafe { ConnectNamedPipe(pipe.0, None) } {
            Ok(()) => true,
            Err(e) => {
                e.code() == ERROR_PIPE_CONNECTED.to_hresult()
                    || e.code() == ERROR_NO_DATA.to_hresult()
            }
        };
        let message = connected.then(|| read_line(pipe));
        unsafe {
            let _ = DisconnectNamedPipe(pipe.0);
        }
        message
    }

    pub(super) fn serve(pipe: Pipe, arrived: impl Fn(Message)) {
        loop {
            if let Some(m) = serve_one(&pipe) {
                arrived(m);
            }
        }
    }

    fn read_line(pipe: &Pipe) -> Message {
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
    pub(super) fn serve(_: super::Listener, _: impl Fn(super::Message)) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "linux")]
    use std::path::PathBuf;

    fn urls(list: &[&str]) -> Message {
        Message {
            urls: list.iter().map(|u| u.to_string()).collect(),
            token: None,
        }
    }

    #[test]
    fn a_message_carries_the_addresses_there_and_back() {
        let m = urls(&["https://a.example/", "http://b.example/x?y=1"]);
        assert_eq!(decode(&encode(&m)), m);
        assert!(decode("not json").urls.is_empty());
        let many = Message {
            urls: vec!["https://c.example/".to_string(); 150],
            token: None,
        };
        assert_eq!(decode(&encode(&many)).urls.len(), 100);
        assert!(decode(&"x".repeat(70_000)).urls.is_empty());
    }

    #[test]
    fn a_message_carries_the_launchers_activation_token() {
        let m = Message {
            urls: vec![],
            token: Some("gnome-shell/Files/1234-5-ctb_TIME90".into()),
        };
        assert_eq!(decode(&encode(&m)), m);
        assert_eq!(decode(r#"{"urls":[],"token":"bad\ntoken"}"#).token, None);
        let long = format!(r#"{{"urls":[],"token":"{}"}}"#, "x".repeat(300));
        assert_eq!(decode(&long).token, None);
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
        let Claim::First(listener) = claim(&path, &urls(&[])) else {
            panic!("the first start listens")
        };
        let got = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            read_message(stream)
        });
        let m = Message {
            urls: vec!["https://a.example/".to_string()],
            token: Some("token-1".into()),
        };
        assert!(matches!(claim(&path, &m), Claim::HandedOver));
        assert_eq!(got.join().unwrap(), m);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_socket_a_crashed_app_left_is_taken_over() {
        let path = folder("crashed").join("instance.sock");
        drop(std::os::unix::net::UnixListener::bind(&path).unwrap());
        assert!(path.exists(), "the crashed app's socket is still there");
        assert!(matches!(
            claim(&path, &urls(&["https://a.example/"])),
            Claim::First(_)
        ));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn only_the_person_can_reach_the_socket() {
        use std::os::unix::fs::PermissionsExt;
        let path = folder("mode").join("instance.sock");
        let Claim::First(_listener) = claim(&path, &urls(&[])) else {
            panic!("the first start listens")
        };
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "mode {mode:o}");
    }

    #[cfg(windows)]
    #[test]
    fn a_later_start_hands_its_addresses_to_the_first_over_the_pipe() {
        let name = format!(r"\\.\pipe\ctbrowser-test-{}", std::process::id());
        let Claim::First(pipe) = claim(&name, &urls(&[])) else {
            panic!("the first start makes the pipe")
        };
        let got = std::thread::spawn(move || imp::serve_one(&pipe));
        let m = urls(&["https://a.example/"]);
        assert!(matches!(claim(&name, &m), Claim::HandedOver));
        assert_eq!(got.join().unwrap(), Some(m));
    }

    #[cfg(windows)]
    #[test]
    fn a_start_that_wrote_before_the_first_app_listened_is_still_read() {
        let name = format!(r"\\.\pipe\ctbrowser-test-early-{}", std::process::id());
        let Claim::First(pipe) = claim(&name, &urls(&[])) else {
            panic!("the first start makes the pipe")
        };
        let m = urls(&["https://early.example/"]);
        // Written and closed before the first app calls ConnectNamedPipe (ERROR_NO_DATA).
        assert!(matches!(claim(&name, &m), Claim::HandedOver));
        assert_eq!(imp::serve_one(&pipe), Some(m));
    }
}
