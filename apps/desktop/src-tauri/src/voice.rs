//! Voice search (P4 Task 16, macOS): `SFSpeechRecognizer` with on-device recognition only (nothing
//! said leaves the Mac), fed by an `AVAudioEngine` input tap. What it hears goes to the window's
//! chrome as `voice` events `{ text, done }`; the omnibox shows it and Enter stays the person's.
//! Classes by name and frameworks linked here: no new crate. Other systems, and languages without
//! on-device recognition, offer no voice search. In the e2e build only the mode `voice` has it: it
//! hears "hello world" and no microphone opens.
use serde_json::json;
use tauri::{AppHandle, Emitter, EventTarget};

/// The recognizer's locale for `want` (a BCP 47 tag) among `supported`: the same tag, else its
/// language in `region` (the system's), else the first of its language. `_` and `-` are the same.
/// Only macOS listens (mac::recognizer).
#[cfg(any(target_os = "macos", test))]
pub fn pick_locale(want: &str, region: &str, supported: &[String]) -> Option<String> {
    let norm = |s: &str| s.replace('_', "-").to_ascii_lowercase();
    let want = norm(want);
    let lang = want.split('-').next().unwrap_or_default();
    let regional = format!("{lang}-{}", region.to_ascii_lowercase());
    let mut same: Vec<&String> = supported
        .iter()
        .filter(|s| norm(s).split('-').next() == Some(lang))
        .collect();
    same.sort();
    same.iter()
        .find(|s| norm(s) == want)
        .or_else(|| {
            same.iter()
                .find(|s| !region.is_empty() && norm(s) == regional)
        })
        .or_else(|| same.first())
        .map(|s| (*s).clone())
}

/// The language voice search listens for: the app's, and the system's region.
#[cfg(target_os = "macos")]
fn language() -> (String, String) {
    let system = crate::i18n::system();
    let setting = ct_core::api::settings::get_settings()
        .map(|s| s.language)
        .unwrap_or_default();
    (
        crate::i18n::effective(&setting, &system),
        crate::core::country(&system),
    )
}

/// Whether voice search works here.
pub fn available() -> bool {
    if cfg!(feature = "e2e") {
        return std::env::var("CT_DESKTOP_CHECK").is_ok_and(|m| m == "voice");
    }
    #[cfg(target_os = "macos")]
    {
        let (want, region) = language();
        mac::available(&want, &region)
    }
    #[cfg(not(target_os = "macos"))]
    false
}

/// Sends what was heard to window `n`'s chrome.
fn heard(app: &AppHandle, n: u32, text: &str, done: bool) {
    let _ = app.emit_to(
        EventTarget::webview(crate::window::chrome(n)),
        "voice",
        json!({ "text": text, "done": done }),
    );
}

/// Listens for window `n`: asks for speech recognition and the microphone first. Main thread.
pub fn start(app: &AppHandle, n: u32) -> Result<(), String> {
    if cfg!(feature = "e2e") {
        #[cfg(feature = "e2e")]
        crate::e2e::record("voice", "start");
        heard(app, n, "", false);
        heard(app, n, "hello world", false);
        heard(app, n, "hello world", true);
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        let (want, region) = language();
        mac::start(app.clone(), n, want, region)
    }
    #[cfg(not(target_os = "macos"))]
    Err("no voice search here".into())
}

/// Stops listening; what was heard so far still arrives. Main thread.
pub fn stop() {
    #[cfg(target_os = "macos")]
    mac::stop();
}

#[cfg(target_os = "macos")]
mod mac {
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{Duration, Instant};

    use block2::RcBlock;
    use objc2::msg_send;
    use objc2::rc::{Allocated, Retained};
    use objc2::runtime::{AnyClass, AnyObject, Bool};
    use objc2_foundation::{NSArray, NSError, NSString};
    use tauri::AppHandle;

    use super::heard;

    #[link(name = "Speech", kind = "framework")]
    unsafe extern "C" {}
    #[link(name = "AVFAudio", kind = "framework")]
    unsafe extern "C" {}

    /// SFSpeechRecognizerAuthorizationStatusAuthorized.
    const AUTHORIZED: isize = 3;
    /// Listening ends after this long with nothing heard, after this long of quiet once something
    /// was, or at the most after the last.
    const FIRST: Duration = Duration::from_secs(6);
    const QUIET: Duration = Duration::from_millis(1500);
    const LONGEST: Duration = Duration::from_secs(30);

    struct Session {
        engine: Retained<AnyObject>,
        input: Retained<AnyObject>,
        request: Retained<AnyObject>,
        _task: Retained<AnyObject>,
        /// The task does not keep its recognizer: freed, it ends the task early.
        _recognizer: Retained<AnyObject>,
    }

    thread_local! {
        /// The session listening now (main thread).
        static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
    }
    /// Which session is current: an older one's late answers are dropped.
    static CURRENT: AtomicU64 = AtomicU64::new(0);
    /// When the current session last heard something, in ms since it began (0: nothing yet).
    static LAST: AtomicU64 = AtomicU64::new(0);

    fn recognizer(want: &str, region: &str) -> Option<Retained<AnyObject>> {
        let class = AnyClass::get(c"SFSpeechRecognizer")?;
        let set: Option<Retained<AnyObject>> = unsafe { msg_send![class, supportedLocales] };
        let all: Option<Retained<NSArray<AnyObject>>> = unsafe { msg_send![&*set?, allObjects] };
        let all = all?;
        let ids: Vec<String> = (0..all.count())
            .map(|i| {
                let id: Retained<NSString> =
                    unsafe { msg_send![&*all.objectAtIndex(i), localeIdentifier] };
                id.to_string()
            })
            .collect();
        let id = super::pick_locale(want, region, &ids)?;
        let locale: Option<Retained<AnyObject>> = unsafe {
            msg_send![AnyClass::get(c"NSLocale")?, localeWithLocaleIdentifier: &*NSString::from_str(&id)]
        };
        let blank: Allocated<AnyObject> = unsafe { msg_send![class, alloc] };
        unsafe { msg_send![blank, initWithLocale: &*locale?] }
    }

    pub fn available(want: &str, region: &str) -> bool {
        recognizer(want, region).is_some_and(|r| {
            let local: Bool = unsafe { msg_send![&*r, supportsOnDeviceRecognition] };
            local.as_bool()
        })
    }

    pub fn start(app: AppHandle, n: u32, want: String, region: String) -> Result<(), String> {
        let speech = AnyClass::get(c"SFSpeechRecognizer").ok_or("no Speech framework")?;
        let audio = AnyClass::get(c"AVAudioApplication").ok_or("no AVFAudio framework")?;
        let asked = RcBlock::new(move |status: isize| {
            if status != AUTHORIZED {
                heard(&app, n, "", true);
                return;
            }
            let (app, want, region) = (app.clone(), want.clone(), region.clone());
            let mic = RcBlock::new(move |granted: Bool| {
                if !granted.as_bool() {
                    heard(&app, n, "", true);
                    return;
                }
                let (a, want, region) = (app.clone(), want.clone(), region.clone());
                let _ = app.run_on_main_thread(move || {
                    if let Err(e) = listen(&a, n, &want, &region) {
                        eprintln!("voice: {e}");
                        heard(&a, n, "", true);
                    }
                });
            });
            let _: () =
                unsafe { msg_send![audio, requestRecordPermissionWithCompletionHandler: &*mic] };
        });
        let _: () = unsafe { msg_send![speech, requestAuthorization: &*asked] };
        Ok(())
    }

    fn listen(app: &AppHandle, n: u32, want: &str, region: &str) -> Result<(), String> {
        stop();
        let recognizer = recognizer(want, region).ok_or("no recognizer")?;
        let class = |name: &std::ffi::CStr| AnyClass::get(name).ok_or("a class is missing");
        let engine: Option<Retained<AnyObject>> =
            unsafe { msg_send![class(c"AVAudioEngine")?, new] };
        let engine = engine.ok_or("no audio engine")?;
        let request: Option<Retained<AnyObject>> =
            unsafe { msg_send![class(c"SFSpeechAudioBufferRecognitionRequest")?, new] };
        let request = request.ok_or("no request")?;
        let input: Retained<AnyObject> = unsafe { msg_send![&*engine, inputNode] };
        let format: Retained<AnyObject> = unsafe { msg_send![&*input, outputFormatForBus: 0usize] };
        // A tap in a format without channels raises an Objective-C exception: no microphone.
        let channels: u32 = unsafe { msg_send![&*format, channelCount] };
        let rate: f64 = unsafe { msg_send![&*format, sampleRate] };
        if channels == 0 || rate <= 0.0 {
            return Err("no microphone".into());
        }
        unsafe {
            let _: () = msg_send![&*request, setShouldReportPartialResults: Bool::YES];
            let _: () = msg_send![&*request, setRequiresOnDeviceRecognition: Bool::YES];
        }
        let feed = request.clone();
        let tap = RcBlock::new(move |buffer: *mut AnyObject, _when: *mut AnyObject| {
            if let Some(b) = unsafe { buffer.as_ref() } {
                let _: () = unsafe { msg_send![&*feed, appendAudioPCMBuffer: b] };
            }
        });
        let _: () = unsafe {
            msg_send![&*input, installTapOnBus: 0usize, bufferSize: 1024u32, format: &*format, block: &*tap]
        };
        let _: () = unsafe { msg_send![&*engine, prepare] };
        let mut error: *mut NSError = std::ptr::null_mut();
        let started: Bool = unsafe { msg_send![&*engine, startAndReturnError: &mut error] };
        if !started.as_bool() {
            let _: () = unsafe { msg_send![&*input, removeTapOnBus: 0usize] };
            return Err("the microphone did not start".into());
        }
        let id = CURRENT.fetch_add(1, Ordering::SeqCst) + 1;
        LAST.store(0, Ordering::SeqCst);
        let began = Instant::now();
        let to = app.clone();
        // The recognizer answers on the main queue.
        let answer = RcBlock::new(move |result: *mut AnyObject, error: *mut NSError| {
            if CURRENT.load(Ordering::SeqCst) != id {
                return;
            }
            let mut done = !error.is_null();
            let mut text = String::new();
            if let Some(r) = unsafe { result.as_ref() } {
                let best: Retained<AnyObject> = unsafe { msg_send![r, bestTranscription] };
                let said: Retained<NSString> = unsafe { msg_send![&*best, formattedString] };
                text = said.to_string();
                let last: Bool = unsafe { msg_send![r, isFinal] };
                done |= last.as_bool();
                LAST.store(began.elapsed().as_millis().max(1) as u64, Ordering::SeqCst);
            }
            heard(&to, n, &text, done);
            if done {
                stop();
            }
        });
        let task: Retained<AnyObject> = unsafe {
            msg_send![&*recognizer, recognitionTaskWithRequest: &*request, resultHandler: &*answer]
        };
        SESSION.with(|s| {
            *s.borrow_mut() = Some(Session {
                engine,
                input,
                request,
                _task: task,
                _recognizer: recognizer,
            })
        });
        heard(app, n, "", false);
        let app = app.clone();
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_millis(250));
                if CURRENT.load(Ordering::SeqCst) != id {
                    return;
                }
                let now = began.elapsed();
                let last = Duration::from_millis(LAST.load(Ordering::SeqCst));
                let quiet = if last.is_zero() {
                    now >= FIRST
                } else {
                    now - last >= QUIET
                };
                if quiet || now >= LONGEST {
                    let _ = app.run_on_main_thread(move || {
                        if CURRENT.load(Ordering::SeqCst) == id {
                            stop();
                        }
                    });
                    return;
                }
            }
        });
        Ok(())
    }

    /// Ends the audio: the recognizer then gives its last answer.
    pub fn stop() {
        let Some(s) = SESSION.with(|s| s.borrow_mut().take()) else {
            return;
        };
        unsafe {
            let _: () = msg_send![&*s.engine, stop];
            let _: () = msg_send![&*s.input, removeTapOnBus: 0usize];
            let _: () = msg_send![&*s.request, endAudio];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::pick_locale;

    #[test]
    fn the_locale_falls_back_to_its_language() {
        let all = ["en-US", "en-GB", "en-AU", "id-ID", "pt_BR"].map(String::from);
        assert_eq!(pick_locale("en-GB", "US", &all).as_deref(), Some("en-GB"));
        assert_eq!(pick_locale("en", "US", &all).as_deref(), Some("en-US"));
        assert_eq!(pick_locale("en", "", &all).as_deref(), Some("en-AU"));
        assert_eq!(pick_locale("id", "US", &all).as_deref(), Some("id-ID"));
        assert_eq!(pick_locale("pt-BR", "", &all).as_deref(), Some("pt_BR"));
        assert_eq!(pick_locale("xx", "US", &all), None);
    }

    /// The Speech calls behind `available` (debug builds check each message's types): no crash,
    /// whatever this Mac answers.
    #[cfg(target_os = "macos")]
    #[test]
    fn asking_the_recognizer_does_not_crash() {
        let _ = super::mac::available("en", "US");
        let _ = super::mac::available("xx", "");
    }
}
