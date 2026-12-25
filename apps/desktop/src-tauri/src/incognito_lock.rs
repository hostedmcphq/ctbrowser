//! Lock incognito tabs when you leave (macOS, P4 Task 14; spec "Incognito lock (macOS)"): when the
//! screen locks, the Mac sleeps, the app is hidden or a window is minimised, the windows with
//! incognito tabs cover them until Touch ID or the login password opens them again (LAContext,
//! device-owner authentication), as Safari's locked private windows. Leaving for another app never
//! locks: on a desktop that happens all the time.
use tauri::{AppHandle, Manager};

use crate::tabs::Tabs;

/// How the person left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    // Only macOS watches these three (macos::observe); elsewhere a window event is all there is.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    ScreenLocked,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Sleep,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Hidden,
    Minimized,
    OtherApp,
}

/// Whether leaving by `event` locks, with the setting `setting`.
pub fn locks(event: Leave, setting: bool) -> bool {
    setting && event != Leave::OtherApp
}

/// The person left (main thread): with the setting on, every window with an incognito tab locks;
/// a minimised window (`window`) locks alone.
pub fn on_leave(app: &AppHandle, event: Leave, window: Option<u32>) {
    let setting = ct_core::api::settings::get_settings().is_ok_and(|s| s.incognito_lock);
    if !locks(event, setting) {
        return;
    }
    let tabs = app.state::<Tabs>();
    let windows = match (event, window) {
        (Leave::Minimized, Some(n)) => vec![n],
        _ => tabs.windows(),
    };
    for n in windows {
        tabs.lock_window(app, n);
    }
}

/// Asks Touch ID or the login password; when the person passes, every locked window opens again.
/// Ok(false) when they cancelled or failed.
pub async fn unlock(app: &AppHandle) -> Result<bool, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    crate::main_thread::on_main(app, move |_| ask(tx))?;
    let passed = tauri::async_runtime::spawn_blocking(move || rx.recv().unwrap_or(false))
        .await
        .map_err(|e| e.to_string())?;
    if passed {
        crate::main_thread::on_main(app, |a| a.state::<Tabs>().unlock_all(a))?;
    }
    Ok(passed)
}

/// e2e answers the system's question itself and records that it was asked (no prompt).
#[cfg(feature = "e2e")]
pub static E2E_ANSWER: std::sync::Mutex<bool> = std::sync::Mutex::new(false);

fn ask(reply: std::sync::mpsc::Sender<bool>) {
    #[cfg(feature = "e2e")]
    {
        let yes = *E2E_ANSWER.lock().unwrap();
        crate::e2e::record("unlock", if yes { "yes" } else { "no" });
        let _ = reply.send(yes);
    }
    #[cfg(all(not(feature = "e2e"), target_os = "macos"))]
    macos::evaluate(&crate::i18n::tr("unlock_incognito_tabs"), reply);
    // Only macOS locks (the row is hidden elsewhere).
    #[cfg(all(not(feature = "e2e"), not(target_os = "macos")))]
    let _ = reply.send(true);
}

/// Watches the screen lock, sleep, Hide and minimising (main thread, once, in setup). Elsewhere
/// minimising is a window event (window.rs).
#[cfg(target_os = "macos")]
pub fn observe(app: &AppHandle) {
    macos::observe(app);
}

#[cfg(target_os = "macos")]
mod macos {
    use std::cell::RefCell;
    use std::ptr::NonNull;
    use std::sync::Mutex;
    use std::sync::mpsc::Sender;

    use block2::RcBlock;
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, Bool, NSObjectProtocol, ProtocolObject};
    use objc2_app_kit::{
        NSApplicationDidHideNotification, NSWindowDidMiniaturizeNotification, NSWorkspace,
        NSWorkspaceWillSleepNotification,
    };
    use objc2_foundation::{
        NSDistributedNotificationCenter, NSError, NSNotification, NSNotificationCenter,
        NSNotificationName, NSOperationQueue, NSString,
    };
    use tauri::{AppHandle, Manager};

    use super::{Leave, on_leave};
    use crate::tabs::Tabs;

    #[link(name = "LocalAuthentication", kind = "framework")]
    unsafe extern "C" {}

    /// LAPolicyDeviceOwnerAuthentication: Touch ID, else the login password.
    #[cfg_attr(feature = "e2e", allow(dead_code))] // e2e answers itself (super::ask)
    const DEVICE_OWNER: isize = 2;

    thread_local! {
        /// The observers' tokens, kept for the app's life.
        static TOKENS: RefCell<Vec<Retained<ProtocolObject<dyn NSObjectProtocol>>>> = const { RefCell::new(Vec::new()) };
    }

    #[cfg_attr(feature = "e2e", allow(dead_code))]
    pub fn evaluate(reason: &str, reply: Sender<bool>) {
        let Some(class) = AnyClass::get(c"LAContext") else {
            let _ = reply.send(false);
            return;
        };
        let context: Retained<AnyObject> = unsafe { msg_send![class, new] };
        let reply = Mutex::new(Some(reply));
        // The context lives until its answer: the block holds it.
        let held = context.clone();
        let block = RcBlock::new(move |passed: Bool, _error: *mut NSError| {
            let _ = &held;
            if let Some(tx) = reply.lock().unwrap().take() {
                let _ = tx.send(passed.as_bool());
            }
        });
        let reason = NSString::from_str(reason);
        let _: () = unsafe {
            msg_send![&*context, evaluatePolicy: DEVICE_OWNER, localizedReason: &*reason, reply: &*block]
        };
    }

    fn watch(
        center: &NSNotificationCenter,
        name: &NSNotificationName,
        app: &AppHandle,
        event: Leave,
    ) {
        let app = app.clone();
        let block = RcBlock::new(move |_note: NonNull<NSNotification>| on_leave(&app, event, None));
        let token = unsafe {
            center.addObserverForName_object_queue_usingBlock(
                Some(name),
                None,
                Some(&NSOperationQueue::mainQueue()),
                &block,
            )
        };
        TOKENS.with(|t| t.borrow_mut().push(token));
    }

    pub fn observe(app: &AppHandle) {
        let screen = NSString::from_str("com.apple.screenIsLocked");
        watch(
            &NSDistributedNotificationCenter::defaultCenter(),
            &screen,
            app,
            Leave::ScreenLocked,
        );
        let workspace = NSWorkspace::sharedWorkspace().notificationCenter();
        watch(
            &workspace,
            unsafe { NSWorkspaceWillSleepNotification },
            app,
            Leave::Sleep,
        );
        watch(
            &NSNotificationCenter::defaultCenter(),
            unsafe { NSApplicationDidHideNotification },
            app,
            Leave::Hidden,
        );
        minimise(app);
    }

    /// Minimising locks that window: AppKit names the window (tao sends no event for it).
    fn minimise(app: &AppHandle) {
        let app = app.clone();
        let block = RcBlock::new(move |note: NonNull<NSNotification>| {
            let Some(object) = unsafe { note.as_ref() }.object() else {
                return;
            };
            let window = Retained::as_ptr(&object).cast::<std::ffi::c_void>();
            for n in app.state::<Tabs>().windows() {
                let same = app
                    .get_window(&crate::window::label(n))
                    .and_then(|w| w.ns_window().ok())
                    .is_some_and(|p| std::ptr::eq(p.cast_const(), window));
                if same {
                    on_leave(&app, Leave::Minimized, Some(n));
                }
            }
        });
        let token = unsafe {
            NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                Some(NSWindowDidMiniaturizeNotification),
                None,
                Some(&NSOperationQueue::mainQueue()),
                &block,
            )
        };
        TOKENS.with(|t| t.borrow_mut().push(token));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_apps_never_locks() {
        for e in [
            Leave::ScreenLocked,
            Leave::Sleep,
            Leave::Hidden,
            Leave::Minimized,
        ] {
            assert!(locks(e, true));
            assert!(!locks(e, false));
        }
        assert!(!locks(Leave::OtherApp, true));
    }
}
