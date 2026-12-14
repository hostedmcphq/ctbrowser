//! macOS: the core's WebKit content blocker JSON (the same as iOS, docs/09 §3.8) compiled into
//! WKContentRuleLists once, then added to each tab's WKUserContentController before it navigates.
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::MainThreadMarker;
use objc2_foundation::{NSError, NSString, NSURL};
use objc2_web_kit::{WKContentRuleList, WKContentRuleListStore, WKUserContentController};

use super::Engine;

/// Compiled lists. WebKit objects stay on the main thread: they are only touched in `prepare`'s
/// completion handlers and in `with_webview` closures, both of which run there.
struct Lists(Vec<Retained<WKContentRuleList>>);
unsafe impl Send for Lists {}

#[derive(Default)]
pub struct MacEngine {
    lists: Arc<Mutex<Lists>>,
    pending: Arc<AtomicUsize>,
    started: AtomicBool,
}

impl Default for Lists {
    fn default() -> Self {
        Lists(Vec::new())
    }
}

impl Engine for MacEngine {
    fn prepare(&self, core_dir: &Path) -> Result<(), String> {
        let mtm = MainThreadMarker::new().ok_or("prepare runs on the main thread")?;
        let dir = core_dir.join("content_rules");
        let answer = ct_core::platform::dispatch::call(
            "adblock.contentRules",
            &serde_json::json!({"dir": dir.to_string_lossy(), "force": true}).to_string(),
        );
        let v: serde_json::Value = serde_json::from_str(&answer).map_err(|e| e.to_string())?;
        let info = v.get("ok").ok_or_else(|| format!("contentRules: {answer}"))?;
        let mut files: Vec<String> = info["files"].as_array().into_iter().flatten().filter_map(|f| f.as_str().map(String::from)).collect();
        files.extend(info["user_file"].as_str().map(String::from));
        let store_dir = core_dir.join("wk_store");
        std::fs::create_dir_all(&store_dir).map_err(|e| e.to_string())?;
        let store = unsafe {
            let url = NSURL::fileURLWithPath(&NSString::from_str(&store_dir.to_string_lossy()));
            WKContentRuleListStore::storeWithURL(Some(&url), mtm)
        }
        .ok_or("no WKContentRuleListStore")?;
        for (n, name) in files.iter().enumerate() {
            let path = if Path::new(name).is_absolute() { name.into() } else { dir.join(name) };
            let json = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            self.pending.fetch_add(1, Ordering::SeqCst);
            let (lists, pending, id) = (self.lists.clone(), self.pending.clone(), format!("ct-{n}"));
            let done = RcBlock::new(move |list: *mut WKContentRuleList, error: *mut NSError| {
                match unsafe { Retained::retain(list) } {
                    Some(list) => lists.lock().unwrap().0.push(list),
                    None => eprintln!("compile {id} failed: {:?}", unsafe { error.as_ref() }.map(|e| e.localizedDescription())),
                }
                pending.fetch_sub(1, Ordering::SeqCst);
            });
            unsafe {
                store.compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(
                    Some(&NSString::from_str(&format!("ct-{n}"))),
                    Some(&NSString::from_str(&json)),
                    Some(&done),
                );
            }
        }
        self.started.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn install(&self, webview: &tauri::Webview) -> Result<(), String> {
        let lists = self.lists.clone();
        webview
            .with_webview(move |platform| unsafe {
                let controller: &WKUserContentController = &*platform.controller().cast();
                for list in &lists.lock().unwrap().0 {
                    controller.addContentRuleList(list);
                }
            })
            .map_err(|e| e.to_string())
    }

    fn ready(&self) -> bool {
        self.started.load(Ordering::SeqCst) && self.pending.load(Ordering::SeqCst) == 0 && !self.lists.lock().unwrap().0.is_empty()
    }
}
