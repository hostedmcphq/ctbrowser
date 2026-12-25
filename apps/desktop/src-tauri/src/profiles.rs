//! Profiles (docs/superpowers/specs/2026-12-19-profiles-design.md): the core keeps each profile's
//! history, bookmarks, session and downloads; this module keeps its web data apart. Main's is where
//! it always was, in the engine's default place. Every other profile has its own (`on_web_data`):
//! macOS a WebKit data store named by the profile's id, Windows a WebView2 profile of that name in
//! Main's user data folder (one browser process for all), Linux a folder of its own inside the one
//! the core deletes with the profile.
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};
use std::time::Duration;

use ct_core::api::profiles as core;
use ct_core::domain::model::{MAIN_PROFILE, Profile, Profiles};
use tauri::webview::WebviewBuilder;
use tauri::{AppHandle, Emitter, EventTarget, Manager, Wry};

use crate::main_thread::on_main;
use crate::tabs::Tabs;

/// The active profile's id, read when the core starts and set by a switch. Kept here: it is asked
/// for on the main thread, and a core that cannot answer must never make it Main.
static ACTIVE: Mutex<Option<String>> = Mutex::new(None);

/// Held while something acts for the active profile (`while_active`); a switch waits for it.
static SWITCHING: RwLock<()> = RwLock::new(());

/// The active profile's id. Before the core runs there is only Main.
pub fn active_id() -> String {
    let active = ACTIVE.lock().unwrap().clone();
    active.unwrap_or_else(|| MAIN_PROFILE.into())
}

/// The core runs: the profile it opened in. Without it the app does not start, as without the core:
/// a guess could open one profile's tabs on another's logins.
pub fn core_started() -> Result<(), String> {
    let active = core::list().map_err(said)?.active;
    *ACTIVE.lock().unwrap() = Some(active);
    Ok(())
}

/// Makes `id` the active profile, once nothing acts for the one before any more.
pub fn activate(id: &str) -> Result<(), String> {
    let _none = SWITCHING.write().unwrap();
    core::switch(id.into()).map_err(said)?;
    *ACTIVE.lock().unwrap() = Some(id.into());
    Ok(())
}

/// Runs `act` if profile `id` is active, and no switch happens until it ends; None when another one
/// is. The core's history, bookmarks and site settings are always the active profile's. `act` must
/// not wait for the main thread: a switch runs there.
pub fn while_active<T>(id: &str, act: impl FnOnce() -> T) -> Option<T> {
    let _stays = SWITCHING.read().unwrap();
    (active_id() == id).then(act)
}

/// The bytes of a profile's id; None for Main, whose web data has no identifier.
pub fn uuid_bytes(id: &str) -> Option<[u8; 16]> {
    if id.len() != 36 {
        return None;
    }
    let mut bytes = [0u8; 16];
    let mut at = 0;
    let mut high = None;
    for (i, c) in id.bytes().enumerate() {
        if matches!(i, 8 | 13 | 18 | 23) {
            if c != b'-' {
                return None;
            }
            continue;
        }
        let digit = (c as char).to_digit(16)? as u8;
        match high.take() {
            None => high = Some(digit),
            Some(h) => {
                bytes[at] = h << 4 | digit;
                at += 1;
            }
        }
    }
    Some(bytes)
}

/// A new profile's id: a random (version 4) UUID in lower case, as the core asks.
fn new_id() -> Result<String, String> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(|e| e.to_string())?;
    b[6] = b[6] & 0x0f | 0x40;
    b[8] = b[8] & 0x3f | 0x80;
    let mut id = String::with_capacity(36);
    for (i, byte) in b.iter().enumerate() {
        if matches!(i, 4 | 6 | 8 | 10) {
            id.push('-');
        }
        id.push_str(&format!("{byte:02x}"));
    }
    Ok(id)
}

/// The folder of profile `id`, not Main, which the core deletes with it.
fn own_dir(data: &Path, id: &str) -> PathBuf {
    data.join("profiles").join(id)
}

/// Where profile `id` keeps its site icons, below the data folder: Main where they always were, the
/// others in the folder the core deletes with the profile.
pub fn icons_in(data: &Path, id: &str) -> PathBuf {
    match id {
        MAIN_PROFILE => data.join("favicons"),
        _ => own_dir(data, id).join("favicons"),
    }
}

/// Linux: where profile `id` keeps its web data; None for Main, whose data is in the engine's own
/// folder.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn web_dir(data: &Path, id: &str) -> Option<PathBuf> {
    uuid_bytes(id)?;
    Some(own_dir(data, id).join("web"))
}

/// `builder` on the web data of `profile`. Not for an incognito page, whose data is its own.
pub fn on_web_data(
    app: &AppHandle,
    builder: WebviewBuilder<Wry>,
    profile: &str,
) -> tauri::Result<WebviewBuilder<Wry>> {
    #[cfg(target_os = "linux")]
    {
        // Without the folder no page: it would open on Main's logins.
        let data =
            crate::core::folder(app).map_err(|e| tauri::Error::Io(std::io::Error::other(e)))?;
        Ok(match web_dir(&data, profile) {
            Some(dir) => builder.data_directory(dir),
            None => builder,
        })
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = app;
        Ok(match uuid_bytes(profile) {
            Some(id) => builder.profile_identifier(id),
            None => builder,
        })
    }
}

/// Whether the engine keeps web data for profile `id`, not Main. Not on the main thread.
#[cfg_attr(all(target_os = "macos", not(feature = "e2e")), allow(dead_code))]
pub fn web_kept(app: &AppHandle, id: &str) -> bool {
    #[cfg(target_os = "linux")]
    {
        let _ = app;
        crate::core::dir()
            .and_then(|data| web_dir(&data, id))
            .is_some_and(|dir| dir.exists())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let found = tauri::async_runtime::block_on(app.fetch_profile_identifiers());
        uuid_bytes(id).is_some_and(|b| found.map_or(true, |f| f.contains(&b)))
    }
}

/// Every profile's id, Main's first; only Main's when the core cannot say.
pub fn ids() -> Vec<String> {
    core::list().map_or_else(
        |_| vec![MAIN_PROFILE.to_string()],
        |p| p.profiles.into_iter().map(|p| p.id).collect(),
    )
}

/// Every profile's icon folder (Clear data on exit clears them all).
pub fn icon_dirs() -> Vec<PathBuf> {
    let Some(data) = crate::core::dir() else {
        return Vec::new();
    };
    ids().iter().map(|id| icons_in(&data, id)).collect()
}

/// The profiles opened in this run: one left in this run comes back with its tabs, one opened for
/// the first time follows Reopen tabs on start.
static OPENED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Whether profile `id` was open in this run.
fn opened(id: &str) -> bool {
    OPENED.lock().unwrap().iter().any(|o| o == id)
}

fn first_open(opened: &mut Vec<String>, id: &str) -> bool {
    let first = !opened.iter().any(|o| o == id);
    if first {
        opened.push(id.into());
    }
    first
}

/// How often, and how long apart, the data of a deleted profile is asked to go while something of
/// the engine still holds it.
const TRIES: u32 = 20;
const AGAIN: Duration = Duration::from_millis(500);

/// Deletes `dir`, `tries` times with `pause` between: Windows keeps a file that is still open, and
/// WebKitGTK may write one more after the folder went. False when it is still there; the core takes
/// it at the next start.
fn remove_folder(dir: &Path, tries: u32, pause: Duration) -> bool {
    for n in 0..tries {
        if n > 0 {
            std::thread::sleep(pause);
        }
        let _ = std::fs::remove_dir_all(dir);
    }
    !dir.exists()
}

/// Deletes what WebKit (macOS) or WebView2 (Windows) keeps for the profile of `bytes`, on a thread
/// of its own. Both refuse while a page of it is still closing; what stays after that, the next
/// start's sweep takes.
#[cfg(any(target_os = "macos", windows))]
fn remove_web(app: &AppHandle, bytes: [u8; 16]) {
    let app = app.clone();
    std::thread::spawn(move || {
        for n in 0..TRIES {
            if n > 0 {
                std::thread::sleep(AGAIN);
            }
            if tauri::async_runtime::block_on(app.remove_profile(bytes)).is_ok() {
                return;
            }
        }
    });
}

/// Removes the web data no profile owns (a deletion cut short). Linux needs none: there it is in
/// the profile's folder, and the core removes those no profile owns.
#[cfg(any(target_os = "macos", windows))]
fn sweep(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        use tauri::async_runtime::block_on;
        // Found first, then the list: a profile made meanwhile is in the list.
        let Ok(found) = block_on(app.fetch_profile_identifiers()) else {
            return;
        };
        let Ok(all) = core::list() else {
            return;
        };
        let ids: Vec<String> = all.profiles.into_iter().map(|p| p.id).collect();
        for bytes in unowned(found, &ids) {
            let _ = block_on(app.remove_profile(bytes));
        }
    });
}

/// The web data of `found` that none of the profiles `all` owns. Without Main in it the list is
/// not whole, and nothing is known to be unowned.
#[cfg_attr(target_os = "linux", allow(dead_code))]
fn unowned(found: Vec<[u8; 16]>, all: &[String]) -> Vec<[u8; 16]> {
    if !all.iter().any(|id| id == MAIN_PROFILE) {
        return Vec::new();
    }
    let owned: Vec<[u8; 16]> = all.iter().filter_map(|id| uuid_bytes(id)).collect();
    found.into_iter().filter(|b| !owned.contains(b)).collect()
}

/// Notes that profile `id` opens; true for the first time in this run.
pub fn opening(id: &str) -> bool {
    first_open(&mut OPENED.lock().unwrap(), id)
}

/// The app starts in its last profile: opened, and web data no profile owns goes. Never in an e2e or
/// a debug run: its data folder does not know the profiles of the installed app, whose web data may
/// be in the same place.
pub fn started(app: &AppHandle) {
    let id = active_id();
    crate::downloads::forget_stale(&id);
    opening(&id);
    #[cfg(any(target_os = "macos", windows))]
    if !crate::window::checking() && !cfg!(debug_assertions) {
        sweep(app);
    }
    #[cfg(target_os = "linux")]
    let _ = app;
}

fn said(e: impl std::fmt::Debug) -> String {
    format!("{e:?}")
}

/// The profiles as the chrome shows them: the active one's tabs are counted now, another's are
/// those it was left with.
pub fn list(app: &AppHandle) -> Result<Profiles, String> {
    let mut all = core::list().map_err(said)?;
    let open = on_main(app, |a| a.state::<Tabs>().kept_count())?;
    for p in all.profiles.iter_mut().filter(|p| p.id == all.active) {
        p.tabs = open;
    }
    Ok(all)
}

/// A new profile; it does not open by itself.
pub fn create(app: &AppHandle, name: String, color: u8) -> Result<Profile, String> {
    let made = core::create(new_id()?, name, color).map_err(said)?;
    changed(app);
    Ok(made)
}

pub fn update(app: &AppHandle, id: String, name: String, color: u8) -> Result<Profile, String> {
    let saved = core::update(id, name, color).map_err(said)?;
    changed(app);
    Ok(saved)
}

/// Deletes profile `id` (never Main or the active one) with everything it kept here; downloaded
/// files stay.
pub fn delete(app: &AppHandle, id: &str) -> Result<(), String> {
    if id == MAIN_PROFILE || id == active_id() {
        return Err("the main and the active profile stay".into());
    }
    // Its downloads, waiting or on their way: these hold its data store.
    crate::wifi_wait::profile_gone(id);
    let gone = id.to_string();
    on_main(app, move |a| a.state::<Tabs>().drop_left(a, &gone))?;
    core::delete(id.into()).map_err(said)?;
    OPENED.lock().unwrap().retain(|o| o != id);
    #[cfg(target_os = "macos")]
    {
        let gone = id.to_string();
        on_main(app, move |a| mac::remove(a, &gone))?;
    }
    // Emptied first, as on macOS: WebView2 may hold the profile's files until the app quits.
    #[cfg(windows)]
    if let Some(bytes) = uuid_bytes(id) {
        let (app, id) = (app.clone(), id.to_string());
        std::thread::spawn(move || {
            if web_kept(&app, &id) {
                let _ = crate::site_data::clear(&app, &id, None, true, true);
            }
            remove_web(&app, bytes);
        });
    }
    // What the core could not take of its folder, or was written there since.
    if let Some(data) = crate::core::dir() {
        let dir = own_dir(&data, id);
        std::thread::spawn(move || remove_folder(&dir, TRIES, AGAIN));
    }
    changed(app);
    Ok(())
}

/// Opens profile `id` in the whole app. False when incognito tabs are open and `force` is not set:
/// they close on a switch, so the chrome asks first.
pub fn switch(app: &AppHandle, id: String, force: bool) -> Result<bool, String> {
    if !opened(&id) {
        crate::downloads::forget_stale(&id);
    }
    let switched = on_main(app, move |a| {
        let tabs = a.state::<Tabs>();
        if !force && id != active_id() && tabs.incognito_open() {
            return Ok(false);
        }
        tabs.switch_profile(a, &id).map(|()| true)
    })?;
    // Its other windows, the main thread free between them.
    while on_main(app, |a| a.state::<Tabs>().open_next_window(a))? {}
    switched
}

/// Every chrome: the avatar, the panel and Settings › Profiles follow. `running`: the active
/// profile's downloads on their way.
pub fn changed(app: &AppHandle) {
    let running = crate::downloads::running_bytes().len();
    for w in app.state::<Tabs>().windows() {
        let _ = app.emit_to(
            EventTarget::webview(crate::window::chrome(w)),
            "profiles-changed",
            serde_json::json!({ "running": running }),
        );
    }
}

#[cfg(target_os = "macos")]
pub use mac::{page_store, stores, web_store};

/// WebKit's side: one data store per profile. Main thread only, as WebKit.
#[cfg(target_os = "macos")]
mod mac {
    use std::cell::RefCell;

    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_foundation::{NSDate, NSUUID};
    use objc2_web_kit::WKWebsiteDataStore;
    use tauri::AppHandle;

    use super::{active_id, uuid_bytes};

    thread_local! {
        /// The active profile's store with its id, kept so its Secure DNS proxy stays set.
        static STORE: RefCell<Option<(String, Retained<WKWebsiteDataStore>)>> =
            const { RefCell::new(None) };
    }

    /// Profile `id`'s store: WebKit answers the same one for an identifier while it is in use.
    fn open(id: &str, mtm: MainThreadMarker) -> Retained<WKWebsiteDataStore> {
        match uuid_bytes(id) {
            Some(bytes) => unsafe {
                WKWebsiteDataStore::dataStoreForIdentifier(&NSUUID::from_bytes(bytes), mtm)
            },
            None => unsafe { WKWebsiteDataStore::defaultDataStore(mtm) },
        }
    }

    /// The active profile's store, with Secure DNS as it is now when it was just opened.
    pub fn web_store(mtm: MainThreadMarker) -> Retained<WKWebsiteDataStore> {
        let id = active_id();
        STORE.with(|s| {
            let mut kept = s.borrow_mut();
            match &*kept {
                Some((of, store)) if *of == id => store.clone(),
                _ => {
                    let store = open(&id, mtm);
                    crate::secure_dns::macos::configure(&store, crate::secure_dns::USER_NORMAL);
                    *kept = Some((id, store.clone()));
                    store
                }
            }
        })
    }

    /// Profile `id`'s store for a new page, with Secure DNS as it is now: the active one's, or that
    /// of one that was left and still has a file to fetch. Hold it until the page is made.
    pub fn page_store(id: &str, mtm: MainThreadMarker) -> Retained<WKWebsiteDataStore> {
        if id == active_id() {
            return web_store(mtm);
        }
        let store = open(id, mtm);
        crate::secure_dns::macos::configure(&store, crate::secure_dns::USER_NORMAL);
        store
    }

    /// Every profile's store (Clear data on exit, the cache limit).
    pub fn stores(mtm: MainThreadMarker) -> Vec<Retained<WKWebsiteDataStore>> {
        super::ids().iter().map(|id| open(id, mtm)).collect()
    }

    /// Deletes what profile `id` kept in WebKit: its data at once, then the store itself.
    pub fn remove(app: &AppHandle, id: &str) {
        let (Some(mtm), Some(bytes)) = (MainThreadMarker::new(), uuid_bytes(id)) else {
            return;
        };
        STORE.with(|s| {
            s.borrow_mut().take_if(|(of, _)| of == id);
        });
        let app = app.clone();
        let emptied = RcBlock::new(move || super::remove_web(&app, bytes));
        unsafe {
            open(id, mtm).removeDataOfTypes_modifiedSince_completionHandler(
                &WKWebsiteDataStore::allWebsiteDataTypes(mtm),
                &NSDate::distantPast(),
                &emptied,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_acts_for_a_profile_that_was_left_does_not_run() {
        let mut ran = 0;
        assert_eq!(while_active(MAIN_PROFILE, || 7), Some(7));
        assert_eq!(while_active("another", || ran += 1), None);
        assert_eq!(ran, 0);
    }

    #[test]
    fn the_sweep_takes_only_what_no_profile_owns() {
        let id = "00112233-4455-6677-8899-aabbccddeeff";
        let (mine, lost) = (uuid_bytes(id).unwrap(), [7u8; 16]);
        let all = [MAIN_PROFILE.to_string(), id.to_string()];
        assert_eq!(unowned(vec![mine, lost], &all), vec![lost]);
        // A list without Main is no list: nothing goes.
        assert!(unowned(vec![mine, lost], &[]).is_empty());
        assert!(unowned(vec![mine, lost], &[id.to_string()]).is_empty());
    }

    #[test]
    fn an_id_gives_the_bytes_of_its_uuid() {
        assert_eq!(
            uuid_bytes("00112233-4455-6677-8899-aabbccddeeff"),
            Some([
                0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd,
                0xee, 0xff
            ])
        );
        for bad in [
            MAIN_PROFILE,
            "",
            "00112233-4455-6677-8899-aabbccddeef",
            "00112233-4455-6677-8899-aabbccddeefg",
            "0011223344556677-8899-aabbccddeeff---",
        ] {
            assert_eq!(uuid_bytes(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_new_id_is_a_lower_case_version_4_uuid() {
        let (a, b) = (new_id().unwrap(), new_id().unwrap());
        assert_ne!(a, b);
        for id in [a, b] {
            assert_eq!(id.len(), 36);
            assert_eq!(id, id.to_lowercase());
            let bytes = uuid_bytes(&id).expect("a UUID");
            assert_eq!(bytes[6] >> 4, 4, "version 4");
            assert_eq!(bytes[8] >> 6, 0b10, "the RFC's variant");
        }
    }

    #[test]
    fn linux_keeps_web_data_in_the_folder_the_core_deletes() {
        let data = Path::new("/data");
        let id = "00112233-4455-6677-8899-aabbccddeeff";
        // Main's is the engine's own folder, where today's logins are.
        assert_eq!(web_dir(data, MAIN_PROFILE), None);
        assert_eq!(
            web_dir(data, id),
            Some(data.join("profiles").join(id).join("web"))
        );
        // Nothing that is no id gets a path.
        assert_eq!(web_dir(data, "../main"), None);
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ct-profiles-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("web")).unwrap();
        std::fs::write(dir.join("web/cookies"), "x").unwrap();
        dir
    }

    #[test]
    fn a_folder_written_to_after_the_delete_goes_too() {
        let dir = folder("late");
        let late = dir.clone();
        let writer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(60));
            // The remover can take the folder between the two steps (Windows): as an engine
            // would, the writer makes it again.
            let write = || {
                std::fs::create_dir_all(late.join("web"))?;
                std::fs::write(late.join("web/cookies"), "late")
            };
            assert!((0..5).any(|_| write().is_ok()), "the late write happened");
        });
        assert!(remove_folder(&dir, 10, Duration::from_millis(30)));
        writer.join().unwrap();
        assert!(!dir.exists());
    }

    #[test]
    fn a_folder_that_is_not_there_is_gone() {
        assert!(remove_folder(
            Path::new("/no/such/ct-profile"),
            2,
            Duration::from_millis(1)
        ));
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_still_held_is_left_to_the_next_start() {
        use std::os::unix::fs::PermissionsExt;
        let dir = folder("held");
        let mode = |m| std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(m)).unwrap();
        mode(0o500);
        let gone = remove_folder(&dir, 2, Duration::from_millis(1));
        mode(0o700);
        assert!(!gone);
        assert!(remove_folder(&dir, 1, Duration::from_millis(1)));
    }

    #[test]
    fn main_keeps_its_icons_where_they_are() {
        let data = std::path::Path::new("/data");
        assert_eq!(icons_in(data, MAIN_PROFILE), data.join("favicons"));
        assert_eq!(
            icons_in(data, "00112233-4455-6677-8899-aabbccddeeff"),
            data.join("profiles/00112233-4455-6677-8899-aabbccddeeff/favicons")
        );
    }

    #[test]
    fn a_profile_is_first_opened_once_in_a_run() {
        let mut opened = Vec::new();
        assert!(first_open(&mut opened, "a"));
        assert!(!first_open(&mut opened, "a"));
        assert!(first_open(&mut opened, "b"));
    }
}
