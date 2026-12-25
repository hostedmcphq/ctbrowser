//! Downloads (docs/09 §6; docs/superpowers/plans/2026-12-08-desktop-daily.md, Task 6): a file a
//! page downloads goes to the system Downloads folder under a safe, unused name; the core keeps
//! its record, and the chrome of the tab's window shows how it went.
use std::collections::{HashMap, VecDeque};
#[cfg(not(target_os = "macos"))]
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use ct_core::api::downloads as core;
use ct_core::domain::model::DownloadStatus;
use serde::Serialize;
#[cfg(not(target_os = "linux"))]
use tauri::webview::DownloadEvent;
use tauri::{AppHandle, Emitter, EventTarget, Manager};

use crate::tabs::Tabs;
use crate::window;

/// Windows will not create files with these names, whatever the extension.
const RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// A file name a site suggested, made safe to save in the Downloads folder (Review Focus 4): no
/// folder separators or characters a desktop OS refuses, not hidden, not a reserved device name,
/// at most 200 bytes with its extension kept, and "download" when nothing is left.
pub fn safe_name(name: &str) -> String {
    let mapped: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let edge = |c: char| c == '.' || c.is_whitespace();
    let mut safe = mapped
        .trim_start_matches(edge)
        .trim_end_matches(edge)
        .to_string();
    if safe.is_empty() {
        return "download".into();
    }
    let stem = safe.split('.').next().unwrap_or("").to_ascii_uppercase();
    if RESERVED.contains(&stem.as_str()) {
        safe.insert(0, '_');
    }
    if safe.len() > 200 {
        let ext = safe
            .rsplit_once('.')
            .map(|(_, e)| format!(".{e}"))
            .filter(|e| e.len() <= 16)
            .unwrap_or_default();
        let mut end = 200 - ext.len();
        while !safe.is_char_boundary(end) {
            end -= 1;
        }
        safe = format!("{}{ext}", &safe[..end]);
    }
    safe
}

/// `name` in `dir`, or `name (1)`, `name (2)`, … before the extension, the first path `taken`
/// does not claim (a file there, or a download on its way to it).
pub fn unique_path(dir: &Path, name: &str, taken: impl Fn(&Path) -> bool) -> PathBuf {
    let first = dir.join(name);
    if !taken(&first) {
        return first;
    }
    let path = Path::new(name);
    let stem = path
        .file_stem()
        .map_or(name.into(), |s| s.to_string_lossy());
    let ext = path.extension().map(|e| e.to_string_lossy());
    let mut candidate = first;
    for n in 1..10_000 {
        candidate = dir.join(match &ext {
            Some(e) => format!("{stem} ({n}).{e}"),
            None => format!("{stem} ({n})"),
        });
        if !taken(&candidate) {
            break;
        }
    }
    candidate
}

/// The site's name for a download from the engine's destination: the engine numbers it against
/// the system Downloads folder (`file (2).bin` when `file.bin` is there), so a ` (n)` whose name
/// without it is in that folder is the engine's, and goes.
pub fn engine_name(destination: &Path) -> Option<String> {
    let name = destination.file_name()?.to_string_lossy().into_owned();
    let dir = destination.parent()?;
    let mut from = 0;
    while let Some(at) = name[from..].find(" (").map(|i| from + i) {
        let rest = &name[at + 2..];
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        if digits > 0 && rest[digits..].starts_with(')') {
            let bare = format!("{}{}", &name[..at], &rest[digits + 1..]);
            if dir.join(&bare).exists() {
                return Some(bare);
            }
        }
        from = at + 2;
    }
    Some(name)
}

/// The program and arguments that show `path` in the system's file manager: selected on Windows,
/// its folder on Linux (xdg-open cannot select a file). macOS uses NSWorkspace (`reveal_path`).
#[cfg(not(target_os = "macos"))]
pub fn reveal_command(path: &Path) -> (&'static str, Vec<OsString>) {
    if cfg!(windows) {
        ("explorer", vec!["/select,".into(), path.into()])
    } else {
        let folder = path.parent().unwrap_or(Path::new("/"));
        ("xdg-open", vec![folder.into()])
    }
}

/// How Windows and Linux open a file with its default app. macOS uses NSWorkspace (`open_file`).
#[cfg(not(target_os = "macos"))]
pub fn open_command(path: &Path) -> (&'static str, Vec<OsString>) {
    let program = if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    (program, vec![path.into()])
}

/// A finished download's record and file, from the core (never a path from the chrome).
fn finished(id: i64) -> Result<(ct_core::domain::model::DownloadRecord, PathBuf), String> {
    let record = core::list_downloads(None)
        .map_err(|e| format!("{e:?}"))?
        .into_iter()
        .find(|d| d.id == id)
        .ok_or("no such download")?;
    if record.status != DownloadStatus::Done {
        return Err("not downloaded".into());
    }
    let path = PathBuf::from(record.local_uri.clone().ok_or("not saved")?);
    Ok((record, path))
}

/// A finished download's file.
fn saved_file(id: i64) -> Result<PathBuf, String> {
    finished(id).map(|(_, path)| path)
}

/// Opens download `id` (Open in the note, the downloads panel and the Downloads screen): a saved
/// page in a new tab of window `n` (offline.rs), any other file with its default app.
pub fn open(app: &AppHandle, n: u32, id: i64) -> Result<(), String> {
    let (record, path) = finished(id)?;
    if crate::offline::is_copy(&record.file_name, record.mime_type.as_deref()) {
        return app.state::<Tabs>().open_offline(app, n, &path).map(|_| ());
    }
    open_file(&path)
}

/// A file with its default app. macOS asks NSWorkspace in process: the Mac App Store build runs in
/// the App Sandbox, where starting /usr/bin/open is not something to rely on.
#[cfg(target_os = "macos")]
fn open_file(path: &Path) -> Result<(), String> {
    let url = file_url(path)?;
    if objc2_app_kit::NSWorkspace::sharedWorkspace().openURL(&url) {
        Ok(())
    } else {
        Err(format!("{}: no app opens it", path.display()))
    }
}

#[cfg(not(target_os = "macos"))]
fn open_file(path: &Path) -> Result<(), String> {
    let (program, args) = open_command(path);
    std::process::Command::new(program)
        .args(args)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// `path` as a file URL for NSWorkspace.
#[cfg(target_os = "macos")]
fn file_url(path: &Path) -> Result<objc2::rc::Retained<objc2_foundation::NSURL>, String> {
    let text = path
        .to_str()
        .ok_or(format!("{}: not UTF-8", path.display()))?;
    Ok(objc2_foundation::NSURL::fileURLWithPath(
        &objc2_foundation::NSString::from_str(text),
    ))
}

/// Takes download `id` off the list; with `delete_file`, its file goes too (Delete file).
pub fn remove(id: i64, delete_file: bool) -> Result<(), String> {
    if delete_file && let Ok(path) = saved_file(id) {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    core::delete_download(id).map_err(|e| format!("{e:?}"))
}

/// Shows download `id` in the file manager. The path comes from the core's record, never from the
/// chrome.
pub fn reveal(id: i64) -> Result<(), String> {
    reveal_path(&saved_file(id)?)
}

/// The file at `path` in its folder, selected where the OS can. macOS: Finder through NSWorkspace,
/// in process (see `open_file`).
#[cfg(target_os = "macos")]
pub fn reveal_path(path: &Path) -> Result<(), String> {
    let url = file_url(path)?;
    let urls = objc2_foundation::NSArray::from_retained_slice(&[url]);
    objc2_app_kit::NSWorkspace::sharedWorkspace().activateFileViewerSelectingURLs(&urls);
    Ok(())
}

#[cfg(not(target_os = "macos"))]
pub fn reveal_path(path: &Path) -> Result<(), String> {
    let (program, args) = reveal_command(path);
    std::process::Command::new(program)
        .args(args)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// A download on its way: its core record, where it is saved, the tab that started it.
struct Going {
    id: i64,
    path: PathBuf,
    name: String,
    tab: u32,
    /// The profile it started in: its record is there, whichever profile is active when it ends.
    profile: String,
}

/// Downloads on their way by URL, oldest first: WebKit names only the URL when one ends.
static GOING: LazyLock<Mutex<HashMap<String, VecDeque<Going>>>> = LazyLock::new(Mutex::default);

/// The download of `url` that ended, off the list: the oldest tab `tab` started, as two tabs can
/// download one address; else the oldest of that tab's `profile` (WebKitGTK tells every tab of a
/// profile), never another profile's.
fn ended(
    going: &mut HashMap<String, VecDeque<Going>>,
    url: &str,
    tab: u32,
    profile: &str,
) -> Option<Going> {
    let of_url = going.get_mut(url)?;
    let own = of_url.iter().position(|g| g.tab == tab);
    let at = own.or_else(|| of_url.iter().position(|g| g.profile == profile))?;
    let done = of_url.remove(at);
    if of_url.is_empty() {
        going.remove(url);
    }
    done
}

/// Downloads the app refused (the save panel's Cancel, a file waiting for Wi-Fi), by address and
/// tab, with when: macOS and Windows still tell of their end, as a failure, which must not end a
/// download of the same address that is running.
#[cfg(not(target_os = "linux"))]
static REFUSED: Mutex<Vec<(String, u32, Instant)>> = Mutex::new(Vec::new());

/// Takes the refusal of `url` in tab `tab` off `list`, if one is there from the last 30 s: an
/// engine that never tells of a refused download leaves none for longer.
#[cfg_attr(target_os = "linux", allow(dead_code))]
fn take_refusal(list: &mut Vec<(String, u32, Instant)>, url: &str, tab: u32, now: Instant) -> bool {
    list.retain(|(_, _, at)| now.duration_since(*at) < Duration::from_secs(30));
    let at = list.iter().position(|(u, t, _)| u == url && *t == tab);
    at.map(|i| list.remove(i)).is_some()
}

/// Whether tab `id` has a download on its way: its webview must stay until it ends (Tabs kept in
/// memory), since the engine's download goes with the webview that started it.
pub fn running_in(id: u32) -> bool {
    GOING
        .lock()
        .unwrap()
        .values()
        .flatten()
        .any(|g| g.tab == id)
}

/// What tab `id` was downloading ends here, without the part that came: its profile is deleted. The
/// rows go with the profile.
pub fn abandon(id: u32) -> Vec<(i64, String)> {
    let mut gone = Vec::new();
    let mut going = GOING.lock().unwrap();
    for g in going.values_mut() {
        g.retain(|g| {
            if g.tab == id {
                let _ = std::fs::remove_file(&g.path);
                gone.push((g.id, g.profile.clone()));
            }
            g.tab != id
        });
    }
    going.retain(|_, g| !g.is_empty());
    gone
}

/// Nobody will hear how tab `id`'s downloads end (its webview went with the last window): their rows
/// say they failed.
pub fn lost(id: u32) {
    for (row, profile) in abandon(id) {
        let _ =
            core::update_download_status(row, DownloadStatus::Failed, None, None, Some(profile));
    }
}

/// Profile `id` opens for the first time in this run: what an earlier run left on its way, or
/// waiting for Wi-Fi, cannot go on.
pub fn forget_stale(id: &str) {
    use DownloadStatus::{Paused, Pending, Running};
    for d in core::list_downloads(Some(id.into())).unwrap_or_default() {
        if matches!(d.status, Pending | Running | Paused) {
            let of = Some(id.into());
            let _ = core::update_download_status(d.id, DownloadStatus::Failed, None, None, of);
        }
    }
}

/// Bytes on disk so far of each download of the active profile on its way, by core id (the
/// downloads panel's progress: WebKit tells no progress, the file grows as it comes). Ids repeat
/// between profiles.
pub fn running_bytes() -> HashMap<i64, u64> {
    let active = crate::profiles::active_id();
    GOING
        .lock()
        .unwrap()
        .values()
        .flatten()
        .filter(|g| g.profile == active)
        .map(|g| (g.id, bytes_so_far(&g.path)))
        .collect()
}

/// Bytes on disk so far of a download to `path`. WebKitGTK holds the place with an empty file,
/// writes to a part file next to it (`.wkdownload`) and moves that there at the end; the other
/// engines write in place.
fn bytes_so_far(path: &Path) -> u64 {
    let size = |p: &Path| std::fs::metadata(p).ok().map(|m| m.len());
    let mut part = path.as_os_str().to_owned();
    part.push(".wkdownload");
    size(Path::new(&part)).or_else(|| size(path)).unwrap_or(0)
}

/// What the chrome hears (event `download`).
#[derive(Clone, Serialize)]
struct Note<'a> {
    id: i64,
    state: &'a str,
    name: &'a str,
}

/// The Downloads folder: the system's, or the e2e one.
pub fn folder(app: &AppHandle) -> Option<PathBuf> {
    #[cfg(feature = "e2e")]
    if let Ok(dir) = std::env::var("CT_DESKTOP_DOWNLOADS") {
        return Some(dir.into());
    }
    app.path().download_dir().ok()
}

/// Download page (P2 Task 9, docs/09 §11.4): tab `tab`'s page as one file in the Downloads
/// folder, listed as a finished download; the note offers Open, which shows it in a tab again.
/// Incognito pages too: the person asked, and the file is theirs.
pub fn save_page(app: &AppHandle, tab: u32) {
    let Some(info) = app
        .state::<Tabs>()
        .tab(tab)
        .filter(|t| t.url.starts_with("http://") || t.url.starts_with("https://"))
    else {
        return;
    };
    let (Some(dir), Some(webview)) = (folder(app), app.get_webview(&crate::tabs::label(tab)))
    else {
        return;
    };
    let name = crate::offline::file_name(&info.title, &info.url, crate::offline::EXT);
    let path = free_path(&dir, &name);
    let after = app.clone();
    let kept = Kept {
        tab,
        page: info,
        profile: crate::tabs::profile_of(tab),
        path: path.clone(),
        mime: crate::offline::MIME,
        state: "saved",
    };
    let done: crate::engine::Saved = Box::new(move |result| keep(&after, kept, result));
    app.state::<crate::Shell>()
        .engine
        .save_page(&webview, &path, done);
}

/// Where a file called `name` goes in `dir`: no other file and no download on its way has the place.
pub(crate) fn free_path(dir: &Path, name: &str) -> PathBuf {
    let _ = std::fs::create_dir_all(dir);
    let going = GOING.lock().unwrap();
    unique_path(dir, name, |p| {
        p.exists() || going.values().flatten().any(|g| g.path == p)
    })
}

/// A file the app made of a page (Download page, Full-page screenshot).
pub(crate) struct Kept {
    pub tab: u32,
    pub page: crate::tablist::TabInfo,
    pub profile: String,
    pub path: PathBuf,
    pub mime: &'static str,
    /// What the chrome hears when it is there.
    pub state: &'static str,
}

/// Lists the file as a finished download, or removes what is there of it when `result` says that it
/// could not be made; the chrome hears which.
pub(crate) fn keep(app: &AppHandle, kept: Kept, result: Result<(), String>) {
    let Kept {
        tab,
        page,
        profile,
        path,
        mime,
        state,
    } = kept;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let size = std::fs::metadata(&path).map_or(0, |m| m.len());
    let recorded = result
        .and_then(|()| match size {
            0 => Err("empty".to_string()),
            _ => Ok(()),
        })
        .and_then(|()| {
            core::create_download(
                page.url,
                name.clone(),
                Some(mime.to_string()),
                None,
                page.incognito,
                Some(profile.clone()),
            )
            .and_then(|r| {
                core::update_download_status(
                    r.id,
                    DownloadStatus::Done,
                    Some(size as i64),
                    Some(path.to_string_lossy().into_owned()),
                    Some(profile.clone()),
                )
                .map(|_| r.id)
            })
            .map_err(|e| format!("{e:?}"))
        });
    match recorded {
        Ok(id) => note(app, &profile, tab, id, state, &name),
        Err(e) => {
            eprintln!("{name}: {e}");
            let _ = std::fs::remove_file(&path);
            note(app, &profile, tab, 0, "not-saved", &name);
        }
    }
}

/// Tells the chrome of `tab`'s window (the focused one if the tab has closed). A download of a
/// profile that was left says nothing: its list has it, and its id means another file here.
pub(crate) fn note(app: &AppHandle, profile: &str, tab: u32, id: i64, state: &str, name: &str) {
    if profile != crate::profiles::active_id() {
        return;
    }
    let tabs = app.state::<Tabs>();
    let Some(n) = tabs.window_of(tab).or_else(|| tabs.focused()) else {
        return;
    };
    let _ = app.emit_to(
        EventTarget::webview(window::chrome(n)),
        "download",
        Note { id, state, name },
    );
}

/// Share image (P2 Task 3): the image written to `dir` (the app's cache folder `share/`) under
/// the name it would download as; files there a day old go first, as Android's `cleanShared`.
#[cfg_attr(windows, allow(dead_code))] // Windows shares the image's address.
pub fn shared_image(dir: &Path, url: &str, bytes: &[u8], mime: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let day = std::time::Duration::from_secs(86_400);
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| t.elapsed().is_ok_and(|age| age >= day));
        if old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    let name = core::suggest_file_name(url.to_string(), None, Some(mime.to_string()));
    let path = unique_path(dir, &safe_name(&name), |p| p.exists());
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path)
}

/// The webview's download hook for tab `tab`: where a file goes, then how it went. Linux has its
/// own hook on the web context ([`watch`]).
#[cfg(not(target_os = "linux"))]
pub fn handle(app: &AppHandle, tab: u32, incognito: bool, event: DownloadEvent<'_>) -> bool {
    match event {
        DownloadEvent::Requested { url, destination } => {
            let address = url.to_string();
            let go = on_requested(app, tab, incognito, url, destination);
            if !go {
                REFUSED.lock().unwrap().push((address, tab, Instant::now()));
            }
            go
        }
        DownloadEvent::Finished { url, path, success } => {
            let now = Instant::now();
            if !success && take_refusal(&mut REFUSED.lock().unwrap(), url.as_str(), tab, now) {
                return true;
            }
            on_finished(app, tab, url.as_str(), path, success)
        }
        _ => true,
    }
}

/// Tab `tab` downloads `url`: where the file goes (`destination`, the engine's name in it), or
/// false to stop it.
fn on_requested(
    app: &AppHandle,
    tab: u32,
    incognito: bool,
    url: tauri::Url,
    destination: &mut PathBuf,
) -> bool {
    // The navigation that became this download ends as a failure on Windows.
    crate::problem::download_started(tab);
    // Read before the save panel: the profile can change while it is open.
    let profile = crate::tabs::profile_of(tab);
    // Large files wait for Wi-Fi (P4 Task 17): held now, started again later, in the row
    // that waited.
    let waited = match crate::wifi_wait::gate(app, tab, incognito, url.as_str()) {
        crate::wifi_wait::Gate::Held => return false,
        crate::wifi_wait::Gate::Go(row) => row,
    };
    let stopped = |how: DownloadStatus| {
        if let Some(id) = waited {
            let _ = core::update_download_status(id, how, None, None, Some(profile.clone()));
        }
        false
    };
    let Some(dir) = folder(app) else {
        return stopped(DownloadStatus::Failed);
    };
    // The engine's name honours Content-Disposition; the URL's is the fallback.
    let suggested = engine_name(destination)
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| core::suggest_file_name(url.to_string(), None, None));
    let _ = std::fs::create_dir_all(&dir);
    let path = {
        let going = GOING.lock().unwrap();
        unique_path(&dir, &safe_name(&suggested), |p| {
            p.exists() || going.values().flatten().any(|g| g.path == p)
        })
    };
    // Ask before downloading (and always in incognito, as Android): the OS's save panel.
    // No lock is held while it is open: other downloads finish meanwhile.
    let ask = incognito || ct_core::api::settings::get_settings().is_ok_and(|s| s.download_ask);
    let path = if ask {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        match crate::save_panel::ask(&dir, &name) {
            Some(chosen) => chosen,
            None => return stopped(DownloadStatus::Cancelled),
        }
    } else {
        path
    };
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let local = path.to_string_lossy().into_owned();
    let row = match waited {
        Some(id) => core::rename_download(id, name.clone(), Some(profile.clone())).map(|()| id),
        None => core::create_download(
            url.to_string(),
            name.clone(),
            None,
            None,
            incognito,
            Some(profile.clone()),
        )
        .map(|r| r.id),
    };
    let started = row.and_then(|id| {
        core::update_download_status(
            id,
            DownloadStatus::Running,
            None,
            Some(local),
            Some(profile.clone()),
        )
        .map(|()| id)
    });
    let Ok(id) = started else {
        note(app, &profile, tab, 0, "failed", &name);
        return false;
    };
    let mut going = GOING.lock().unwrap();
    going.entry(url.to_string()).or_default().push_back(Going {
        id,
        path: path.clone(),
        name: name.clone(),
        tab,
        profile: profile.clone(),
    });
    drop(going);
    *destination = path;
    note(app, &profile, tab, id, "started", &name);
    true
}

/// Tab `tab`'s download of `url` ended, at `path` where the engine says.
fn on_finished(app: &AppHandle, tab: u32, url: &str, path: Option<PathBuf>, success: bool) -> bool {
    let profile = crate::tabs::profile_of(tab);
    let done = ended(&mut GOING.lock().unwrap(), url, tab, &profile);
    let Some(g) = done else {
        return true;
    };
    // macOS names no path; the one chosen at the start is where it went.
    let path = path.unwrap_or(g.path);
    let local = path.to_string_lossy().into_owned();
    let size = std::fs::metadata(&path).ok().map(|m| m.len() as i64);
    if success {
        let _ = core::update_download_status(
            g.id,
            DownloadStatus::Done,
            size,
            Some(local),
            Some(g.profile.clone()),
        );
        note(app, &g.profile, g.tab, g.id, "done", &g.name);
    } else {
        let _ = std::fs::remove_file(&path);
        let _ = core::update_download_status(
            g.id,
            DownloadStatus::Failed,
            None,
            None,
            Some(g.profile.clone()),
        );
        note(app, &g.profile, g.tab, g.id, "failed", &g.name);
    }
    crate::tabs::download_ended(g.tab);
    true
}

/// Linux: WebKitGTK tells of downloads on the web context, where wry hooks a handler for every
/// webview it makes (its default takes every file to its own folder): the first webview made,
/// open or closed, would answer for every download. Each context gets one hook of ours instead,
/// which takes the question from wry's and finds the tab by the download's view.
#[cfg(target_os = "linux")]
pub fn watch(webview: &tauri::Webview, tab: u32) {
    use glib::prelude::ObjectExt;
    use webkit2gtk::{WebContextExt, WebViewExt};
    let app = webview.app_handle().clone();
    let _ = webview.with_webview(move |p| {
        let view = p.inner();
        // SAFETY: the key holds a u32 only, here and in `linux_started`.
        unsafe { view.set_data(TAB_KEY, tab) };
        let Some(context) = view.context() else {
            return;
        };
        // SAFETY: the key holds a bool only.
        if unsafe { context.data::<bool>(WATCHED_KEY) }.is_some() {
            return;
        }
        unsafe { context.set_data(WATCHED_KEY, true) };
        context.connect_download_started(move |_, download| linux_started(&app, download));
    });
}

#[cfg(target_os = "linux")]
const TAB_KEY: &str = "ct-tab";
#[cfg(target_os = "linux")]
const WATCHED_KEY: &str = "ct-downloads";

/// A download began in a Linux webview: the tab its view shows decides where it goes.
#[cfg(target_os = "linux")]
fn linux_started(app: &AppHandle, download: &webkit2gtk::Download) {
    use std::cell::Cell;
    use std::rc::Rc;

    use glib::prelude::ObjectExt;
    use webkit2gtk::{DownloadExt, URIRequestExt, WebViewExt};
    let view = download.web_view();
    // SAFETY: TAB_KEY holds a u32 (`watch`).
    let tab = view
        .as_ref()
        .and_then(|v| unsafe { v.data::<u32>(TAB_KEY) })
        .map(|t| unsafe { *t.as_ref() });
    let Some(tab) = tab else {
        download.cancel();
        return;
    };
    let incognito = view.is_some_and(|v| v.is_ephemeral());
    // wry gives every webview a download handler of its own (by default one that takes every file
    // to its own folder), hooked on the context before this one: each has hooked this download's
    // destination question, and the first to answer would win. Theirs go, so the tab decides.
    // SAFETY: the instance is the live download; the signal is WebKitDownload's own.
    unsafe {
        use glib::prelude::ObjectType;
        use glib::translate::IntoGlib;
        let instance: *mut glib::gobject_ffi::GObject = download.as_ptr().cast();
        let signal = glib::gobject_ffi::g_signal_lookup(
            c"decide-destination".as_ptr(),
            <webkit2gtk::Download as glib::prelude::StaticType>::static_type().into_glib(),
        );
        glib::gobject_ffi::g_signal_handlers_disconnect_matched(
            instance,
            glib::gobject_ffi::G_SIGNAL_MATCH_ID,
            signal,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
    }
    let address = |d: &webkit2gtk::Download| {
        d.request()
            .and_then(|r| r.uri())
            .and_then(|u| u.parse::<tauri::Url>().ok())
    };
    // Only a download this hook let go has a place in the list: a refused one ends too.
    let accepted = Rc::new(Cell::new(false));
    let accept = accepted.clone();
    let asked = app.clone();
    download.connect_decide_destination(move |download, suggested| {
        let Some(url) = address(download) else {
            download.cancel();
            return true;
        };
        let mut destination = folder(&asked).unwrap_or_default().join(suggested);
        // WebKitGTK's 4.x API takes the destination as a URI (only 6.0 takes a path).
        match on_requested(&asked, tab, incognito, url, &mut destination)
            .then(|| tauri::Url::from_file_path(&destination).ok())
            .flatten()
        {
            Some(uri) => {
                accept.set(true);
                download.set_destination(uri.as_str());
            }
            None => download.cancel(),
        }
        true
    });
    let failed = Rc::new(Cell::new(false));
    let fail = failed.clone();
    download.connect_failed(move |_, e| {
        fail.set(true);
        // No address: stderr may end up in the system's log, an incognito file's too.
        if !e.matches(webkit2gtk::DownloadError::CancelledByUser) {
            eprintln!("download: {e}");
        }
    });
    let ended_app = app.clone();
    download.connect_finished(move |download| {
        let Some(url) = address(download).filter(|_| accepted.get()) else {
            return;
        };
        let ok = !failed.get();
        let path = download
            .destination()
            .filter(|_| ok)
            .and_then(|d| tauri::Url::parse(d.as_str()).ok())
            .and_then(|u| u.to_file_path().ok());
        on_finished(&ended_app, tab, url.as_str(), path, ok);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_download_does_not_end_the_running_one() {
        let now = Instant::now();
        let url = "https://a.example/f.zip";
        let mut list = vec![(url.to_string(), 3, now)];
        assert!(!take_refusal(&mut list, url, 4, now), "another tab's");
        assert!(take_refusal(&mut list, url, 3, now));
        assert!(!take_refusal(&mut list, url, 3, now), "once");
        // An engine that never told of it leaves the mark 30 s at most.
        let mut old = vec![(url.to_string(), 3, now)];
        let later = now + Duration::from_secs(31);
        assert!(!take_refusal(&mut old, url, 3, later));
        assert!(old.is_empty());
    }

    #[test]
    fn shared_images_are_named_and_old_ones_go() {
        use std::time::{Duration, SystemTime};
        let dir = std::env::temp_dir().join(format!("ct-share-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let old = dir.join("old.png");
        std::fs::write(&old, b"x").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(2 * 86_400))
            .unwrap();
        let path = shared_image(&dir, "https://a.example/p/cat.png?x=1", b"img", "image/png");
        assert_eq!(path.as_deref().ok(), Some(dir.join("cat.png").as_path()));
        assert_eq!(std::fs::read(dir.join("cat.png")).unwrap(), b"img");
        assert!(!old.exists(), "files a day old go");
        let again =
            shared_image(&dir, "https://a.example/p/cat.png", b"img2", "image/png").unwrap();
        assert_ne!(
            again,
            dir.join("cat.png"),
            "a file being shared is not overwritten"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Two profiles can download the same address at once: the one that ends is the one of the tab
    /// that says so.
    #[test]
    fn a_download_ends_for_the_tab_that_started_it() {
        let one = |id: i64, tab: u32, profile: &str| Going {
            id,
            path: format!("/d/{id}").into(),
            name: String::new(),
            tab,
            profile: profile.into(),
        };
        let mut going = HashMap::from([(
            "https://a.example/f".to_string(),
            VecDeque::from([one(1, 7, "main"), one(1, 9, "work"), one(2, 9, "work")]),
        )]);
        let mut end = |tab, profile: &str| {
            ended(&mut going, "https://a.example/f", tab, profile).map(|g| (g.profile, g.id))
        };
        assert_eq!(end(9, "work"), Some(("work".into(), 1)));
        // A late word from a deleted profile's tab ends nobody else's download.
        assert_eq!(end(3, "gone"), None);
        // A tab not known for it: the oldest of its profile.
        assert_eq!(end(3, "work"), Some(("work".into(), 2)));
        assert_eq!(end(9, "work"), None);
        assert_eq!(end(7, "main"), Some(("main".into(), 1)));
        assert!(going.is_empty());
    }

    /// WebKitGTK writes a download to a part file next to its place and moves it there at the end:
    /// the panel's progress counts that file until then (seen on WebKitGTK 2.52).
    #[test]
    fn bytes_so_far_count_the_part_file_until_the_end() {
        let dir = std::env::temp_dir().join(format!("ct-part-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.bin");
        assert_eq!(bytes_so_far(&path), 0);
        // It holds the place with an empty file meanwhile.
        std::fs::write(&path, b"").unwrap();
        std::fs::write(dir.join("a.bin.wkdownload"), b"12345").unwrap();
        assert_eq!(bytes_so_far(&path), 5);
        std::fs::remove_file(dir.join("a.bin.wkdownload")).unwrap();
        std::fs::write(&path, b"1234567").unwrap();
        assert_eq!(bytes_so_far(&path), 7);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn safe_name_keeps_files_inside_downloads() {
        assert_eq!(safe_name("report.pdf"), "report.pdf");
        assert_eq!(safe_name("../../x"), "_.._x");
        assert_eq!(safe_name("/etc/passwd"), "_etc_passwd");
        assert_eq!(safe_name("a\\b"), "a_b");
        assert_eq!(safe_name("a:b*c?\"<>|.txt"), "a_b_c_____.txt");
        assert_eq!(safe_name("bad\u{0}\n\u{7f}name"), "bad___name");
        assert_eq!(safe_name(".bashrc"), "bashrc");
        assert_eq!(safe_name("trailing. . "), "trailing");
        assert_eq!(safe_name("CON.txt"), "_CON.txt");
        assert_eq!(safe_name("com1"), "_com1");
        for empty in ["", ".", "..", "   ", "..."] {
            assert_eq!(safe_name(empty), "download", "{empty:?}");
        }
        let long = format!("{}.pdf", "é".repeat(150));
        let safe = safe_name(&long);
        assert!(
            safe.len() <= 200 && safe.ends_with(".pdf"),
            "{} bytes",
            safe.len()
        );
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn macos_files_go_to_nsworkspace_as_file_urls() {
        // NSWorkspace in process: the App Sandbox build cannot rely on starting /usr/bin/open.
        let url = file_url(std::path::Path::new("/d/a b.pdf")).unwrap();
        assert!(url.isFileURL());
        assert_eq!(url.path().unwrap().to_string(), "/d/a b.pdf");
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn reveal_selects_the_file_in_its_folder() {
        let path = std::path::Path::new("/d/a b.pdf");
        let (program, args) = reveal_command(path);
        if cfg!(windows) {
            assert_eq!(
                (program, args),
                ("explorer", vec!["/select,".into(), path.into()])
            );
        } else {
            assert_eq!(
                (program, args),
                ("xdg-open", vec![std::ffi::OsString::from("/d")])
            );
        }
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn open_command_per_os() {
        let path = std::path::Path::new("/d/a b.pdf");
        let (program, args) = open_command(path);
        let want = if cfg!(windows) {
            "explorer"
        } else {
            "xdg-open"
        };
        assert_eq!((program, args), (want, vec![path.into()]));
    }

    #[test]
    fn engine_name_drops_the_engines_own_number() {
        let dir = std::env::temp_dir().join(format!("ct-engine-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("file.bin"), b"1").unwrap();
        std::fs::write(dir.join("a.tar.gz"), b"1").unwrap();
        assert_eq!(
            engine_name(&dir.join("file (2).bin")).as_deref(),
            Some("file.bin")
        );
        assert_eq!(
            engine_name(&dir.join("a (1).tar.gz")).as_deref(),
            Some("a.tar.gz")
        );
        assert_eq!(
            engine_name(&dir.join("file.bin")).as_deref(),
            Some("file.bin")
        );
        assert_eq!(
            engine_name(&dir.join("report (2).pdf")).as_deref(),
            Some("report (2).pdf"),
            "the site's own number stays"
        );
        assert_eq!(
            engine_name(&dir.join("x (y).bin")).as_deref(),
            Some("x (y).bin")
        );
        assert_eq!(engine_name(Path::new("/")), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn unique_path_counts_up() {
        let dir = std::env::temp_dir().join(format!("ct-unique-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let first = unique_path(&dir, "a.pdf", |p| p.exists());
        assert_eq!(first, dir.join("a.pdf"));
        std::fs::write(&first, b"1").unwrap();
        let second = unique_path(&dir, "a.pdf", |p| p.exists());
        assert_eq!(second, dir.join("a (1).pdf"));
        std::fs::write(&second, b"2").unwrap();
        assert_eq!(
            unique_path(&dir, "a.pdf", |p| p.exists()),
            dir.join("a (2).pdf")
        );
        std::fs::write(dir.join("file"), b"3").unwrap();
        assert_eq!(
            unique_path(&dir, "file", |p| p.exists()),
            dir.join("file (1)")
        );
        let going = dir.join("a (2).pdf");
        assert_eq!(
            unique_path(&dir, "a.pdf", |p| p.exists() || p == going),
            dir.join("a (3).pdf"),
            "a download on its way holds its name"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
