//! Make CTBrowser your default (docs/09 §11.5; Task 7 of the week 35 plan). macOS: Launch
//! Services, through NSWorkspace, for http and https; macOS asks the person. Linux and Windows
//! register the app as a handler with their packages (week 36), so the Settings row waits for
//! them.
#[cfg(target_os = "macos")]
mod mac {
    use std::sync::mpsc::Sender;

    use block2::RcBlock;
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSBundle, NSError, NSString, NSURL};
    use tauri::AppHandle;

    pub fn is_default() -> bool {
        let Some(page) = NSURL::URLWithString(&NSString::from_str("https://example.com/")) else {
            return false;
        };
        let Some(app) = NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&page) else {
            return false;
        };
        let mine = NSBundle::mainBundle().bundleURL();
        app.absoluteString().map(|s| s.to_string()) == mine.absoluteString().map(|s| s.to_string())
    }

    /// http first, then https; the answer goes to `done`. Main thread.
    pub fn set(app: &AppHandle, done: Sender<Result<(), String>>) {
        scheme(app.clone(), "http", done);
    }

    fn scheme(app: AppHandle, name: &'static str, done: Sender<Result<(), String>>) {
        let mine = NSBundle::mainBundle().bundleURL();
        let answered = RcBlock::new(move |error: *mut NSError| {
            let result = match unsafe { error.as_ref() } {
                Some(e) => Err(e.localizedDescription().to_string()),
                None => Ok(()),
            };
            if result.is_ok() && name == "http" {
                let (next, done) = (app.clone(), done.clone());
                let _ = app.run_on_main_thread(move || scheme(next, "https", done));
            } else {
                let _ = done.send(result);
            }
        });
        NSWorkspace::sharedWorkspace()
            .setDefaultApplicationAtURL_toOpenURLsWithScheme_completionHandler(
                &mine,
                &NSString::from_str(name),
                Some(&answered),
            );
    }
}

/// Whether this OS lets the app ask to be the default from Settings.
pub fn supported() -> bool {
    cfg!(target_os = "macos")
}

/// Whether web links open in CTBrowser now.
pub fn is_default() -> bool {
    #[cfg(target_os = "macos")]
    return mac::is_default();
    #[cfg(not(target_os = "macos"))]
    false
}

/// Asks the OS to make CTBrowser the default browser; the answer goes to `done`. Main thread.
pub fn set(app: &tauri::AppHandle, done: std::sync::mpsc::Sender<Result<(), String>>) {
    #[cfg(target_os = "macos")]
    mac::set(app, done);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        let _ = done.send(Err("not on this OS yet".into()));
    }
}
