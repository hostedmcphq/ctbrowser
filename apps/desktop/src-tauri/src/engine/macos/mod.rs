//! macOS: the core's WebKit content blocker JSON (the same as iOS, docs/09 §3.8) as
//! WKContentRuleLists in a store of the app's own. Each list is looked up by its identifier first and
//! compiled only when the store does not have it; lists of older content are removed. Each tab also
//! gets the navigation proxy (nav.rs) and the `ct` message handler (messages.rs).
mod agent;
mod messages;
mod nav;
pub mod shot;
mod ui;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use block2::RcBlock;
use std::ptr::NonNull;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{MainThreadMarker, msg_send};
use objc2_foundation::{
    NSArray, NSData, NSError, NSMutableURLRequest, NSString, NSURL, NSURLRequest,
};
use objc2_web_kit::{
    WKContentRuleList, WKContentRuleListStore, WKDownload, WKNavigationAction,
    WKUserContentController, WKWebView,
};

use super::Engine;

/// Lists ready to add. WebKit objects stay on the main thread: they are only touched in the store's
/// completion handlers and in `with_webview` closures, both of which run there.
#[derive(Default)]
struct Lists(Vec<Retained<WKContentRuleList>>);
unsafe impl Send for Lists {}

thread_local! {
    /// Each tab's navigation proxy (WebKit holds delegates weakly). Main thread only.
    static PROXIES: RefCell<HashMap<u32, Retained<nav::CtNavigation>>> = RefCell::default();
    /// Each tab's UI proxy (P2 Task 7), held for the same reason. Main thread only.
    static UI_PROXIES: RefCell<HashMap<u32, Retained<ui::CtUi>>> = RefCell::default();
}

#[derive(Default)]
pub struct MacEngine {
    lists: Arc<Mutex<Lists>>,
    /// Bumped each time a new set of lists replaces the old one; a tab's proxy puts the new set on
    /// its controller at its next main-frame navigation (nav.rs).
    generation: Arc<AtomicU64>,
    pending: Arc<AtomicUsize>,
    compiled: Arc<AtomicUsize>,
    started: AtomicBool,
    /// The list that holds network images back, once the store has it (`image_list`).
    images: Arc<Mutex<Lists>>,
}

/// The store's name for the image list. It has no `ct-`, so the sweep of older filter lists
/// leaves it and a profile compiles it once.
const IMAGES_ID: &str = "images-v1";
/// Every image from the network (iOS `ImageRules.source`); a `data:` image still shows.
const IMAGES_RULES: &str = r#"[{"trigger":{"url-filter":"^https?://","resource-type":["image"]},"action":{"type":"block"}}]"#;

/// The JSON of the list at `path`. The app deletes it once WebKit has the list, so when WebKit lost
/// a list the core writes every file again (`force`), once per load (`rewritten`).
fn read_rules(path: &Path, core_dir: &Path, rewritten: &Cell<bool>) -> Result<String, String> {
    match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !rewritten.replace(true) => {
            super::content_rules(core_dir, true)?;
            std::fs::read_to_string(path).map_err(|e| e.to_string())
        }
        read => read.map_err(|e| e.to_string()),
    }
}

pub(super) fn describe(error: *mut NSError) -> String {
    unsafe { error.as_ref() }
        .map(|e| e.localizedDescription().to_string())
        .unwrap_or_else(|| "unknown".into())
}

impl MacEngine {
    /// Looks up or compiles the list a tab adds while its site has images blocked (P3 Task 2).
    fn image_list(&self, store: &Retained<WKContentRuleListStore>) {
        if !self.images.lock().unwrap().0.is_empty() {
            return;
        }
        let (images, compiled, compiler) =
            (self.images.clone(), self.compiled.clone(), store.clone());
        let found = RcBlock::new(move |list: *mut WKContentRuleList, _: *mut NSError| {
            if let Some(list) = unsafe { Retained::retain(list) } {
                images.lock().unwrap().0 = vec![list];
                return;
            }
            let (images, compiled) = (images.clone(), compiled.clone());
            let done =
                RcBlock::new(move |list: *mut WKContentRuleList, error: *mut NSError| {
                    match unsafe { Retained::retain(list) } {
                        Some(list) => {
                            compiled.fetch_add(1, Ordering::SeqCst);
                            images.lock().unwrap().0 = vec![list];
                        }
                        None => eprintln!("compile {IMAGES_ID} failed: {}", describe(error)),
                    }
                });
            unsafe {
                compiler
                    .compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(
                        Some(&NSString::from_str(IMAGES_ID)),
                        Some(&NSString::from_str(IMAGES_RULES)),
                        Some(&done),
                    );
            }
        });
        unsafe {
            store.lookUpContentRuleListForIdentifier_completionHandler(
                Some(&NSString::from_str(IMAGES_ID)),
                Some(&found),
            )
        };
    }

    /// Looks up or compiles every list the core names; when all are in, they replace the lists in
    /// use at once (so a refresh never leaves a tab with half of them).
    fn load(&self, core_dir: &Path) -> Result<(), String> {
        let mtm = MainThreadMarker::new().ok_or("the engine loads on the main thread")?;
        let files = super::content_rules(core_dir, false)?;
        let store_dir = core_dir.join("wk_store");
        std::fs::create_dir_all(&store_dir).map_err(|e| e.to_string())?;
        let store = unsafe {
            let url = NSURL::fileURLWithPath(&NSString::from_str(&store_dir.to_string_lossy()));
            WKContentRuleListStore::storeWithURL(Some(&url), mtm)
        }
        .ok_or("no WKContentRuleListStore")?;
        self.image_list(&store);

        // Lists of older content go; only ours (ct-) are touched.
        let wanted: Vec<String> = files.iter().map(|(id, _)| id.clone()).collect();
        let cleaner = store.clone();
        let sweep = RcBlock::new(move |ids: *mut NSArray<NSString>| {
            let Some(ids) = (unsafe { ids.as_ref() }) else {
                return;
            };
            for id in ids.iter() {
                let id = id.to_string();
                if id.starts_with("ct-") && !wanted.contains(&id) {
                    let gone = RcBlock::new(|_: *mut NSError| {});
                    unsafe {
                        cleaner.removeContentRuleListForIdentifier_completionHandler(
                            Some(&NSString::from_str(&id)),
                            Some(&gone),
                        )
                    };
                }
            }
        });
        unsafe { store.getAvailableContentRuleListIdentifiers(Some(&sweep)) };

        let fresh: Arc<Mutex<Lists>> = Arc::default();
        let left = Arc::new(AtomicUsize::new(files.len()));
        self.pending.fetch_add(1, Ordering::SeqCst);
        let finish: Rc<dyn Fn()> = {
            let (fresh, lists, generation, pending) = (
                fresh.clone(),
                self.lists.clone(),
                self.generation.clone(),
                self.pending.clone(),
            );
            let json: Vec<_> = files.iter().map(|(_, path)| path.clone()).collect();
            Rc::new(move || {
                let new = std::mem::take(&mut fresh.lock().unwrap().0);
                lists.lock().unwrap().0 = new;
                generation.fetch_add(1, Ordering::SeqCst);
                pending.fetch_sub(1, Ordering::SeqCst);
                // WebKit keeps the compiled lists in its store; their JSON (21 MB for Maximum)
                // goes, as on iOS (docs/09 §3.8).
                for path in &json {
                    let _ = std::fs::remove_file(path);
                }
            })
        };
        let rewritten = Rc::new(Cell::new(false));
        if files.is_empty() {
            finish();
        }
        for (id, path) in files {
            let (lists, pending, compiled, compiler) = (
                fresh.clone(),
                (left.clone(), finish.clone()),
                self.compiled.clone(),
                store.clone(),
            );
            let (core_dir, rewritten) = (core_dir.to_path_buf(), rewritten.clone());
            let name = NSString::from_str(&id);
            let found = RcBlock::new(move |list: *mut WKContentRuleList, _: *mut NSError| {
                let one_done = |pending: &(Arc<AtomicUsize>, Rc<dyn Fn()>)| {
                    if pending.0.fetch_sub(1, Ordering::SeqCst) == 1 {
                        (pending.1)();
                    }
                };
                if let Some(list) = unsafe { Retained::retain(list) } {
                    lists.lock().unwrap().0.push(list);
                    one_done(&pending);
                    return;
                }
                let json = match read_rules(&path, &core_dir, &rewritten) {
                    Ok(j) => j,
                    Err(e) => {
                        eprintln!("{}: {e}", path.display());
                        one_done(&pending);
                        return;
                    }
                };
                let list_name = NSString::from_str(&id);
                let (lists, pending, compiled, id) =
                    (lists.clone(), pending.clone(), compiled.clone(), id.clone());
                let done =
                    RcBlock::new(move |list: *mut WKContentRuleList, error: *mut NSError| {
                        match unsafe { Retained::retain(list) } {
                            Some(list) => {
                                compiled.fetch_add(1, Ordering::SeqCst);
                                lists.lock().unwrap().0.push(list);
                            }
                            None => eprintln!("compile {id} failed: {}", describe(error)),
                        }
                        if pending.0.fetch_sub(1, Ordering::SeqCst) == 1 {
                            (pending.1)();
                        }
                    });
                unsafe {
                    compiler.compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(
                        Some(&list_name),
                        Some(&NSString::from_str(&json)),
                        Some(&done),
                    );
                }
            });
            unsafe {
                store
                    .lookUpContentRuleListForIdentifier_completionHandler(Some(&name), Some(&found))
            };
        }
        Ok(())
    }
}

impl Engine for MacEngine {
    fn prepare(&self, core_dir: &Path) -> Result<(), String> {
        self.load(core_dir)?;
        self.started.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn refresh(&self, core_dir: &Path) -> Result<(), String> {
        self.load(core_dir)
    }

    fn install(&self, webview: &tauri::Webview, tab: u32) -> Result<(), String> {
        let (lists, images, generation) = (
            self.lists.clone(),
            self.images.clone(),
            self.generation.clone(),
        );
        webview
            .with_webview(move |platform| unsafe {
                let Some(mtm) = MainThreadMarker::new() else {
                    return;
                };
                let web_view: &WKWebView = &*platform.inner().cast();
                let controller: &WKUserContentController = &*platform.controller().cast();
                // A page needs none of Tauri's scripts (events, titles, eval are native): without
                // them a site cannot see __TAURI_INTERNALS__ and tell the browser is Tauri. The
                // proxy sets the page's own scripts at each main-frame navigation.
                controller.removeAllUserScripts();
                for list in &lists.lock().unwrap().0 {
                    controller.addContentRuleList(list);
                }
                // The browser's own User-Agent from the first page on (agent.rs); a site's own
                // choice takes its place at that site's navigations.
                web_view.setCustomUserAgent(Some(&NSString::from_str(agent::own())));
                // Trackpad pinch zoom on every page (P4 Task 10). It ignores a page's
                // user-scalable=no, so desktop has no Force enable zoom row.
                web_view.setAllowsMagnification(true);
                // Pop-ups only from a click (macOS lets scripts open windows by default).
                let preferences = web_view.configuration().preferences();
                preferences.setJavaScriptCanOpenWindowsAutomatically(false);
                // Safe Browsing (P3 Task 8): WebKit's fraudulent-site warning, always on as on
                // Android, set here rather than left to WebKit's default.
                preferences.setFraudulentWebsiteWarningEnabled(true);
                #[cfg(feature = "e2e")]
                crate::e2e::record("safebrowsing", &tab.to_string());
                let handler = messages::CtMessages::new(mtm, tab);
                controller.addScriptMessageHandler_name(
                    ProtocolObject::from_ref(&*handler),
                    &NSString::from_str("ct"),
                );
                if let Some(inner) = web_view.navigationDelegate() {
                    let proxy = nav::CtNavigation::new(
                        mtm,
                        tab,
                        inner,
                        lists.clone(),
                        images.clone(),
                        generation.clone(),
                    );
                    web_view.setNavigationDelegate(Some(ProtocolObject::from_ref(&*proxy)));
                    PROXIES.with(|p| p.borrow_mut().insert(tab, proxy));
                }
                if let Some(inner) = web_view.UIDelegate() {
                    let proxy = ui::CtUi::new(mtm, tab, inner);
                    web_view.setUIDelegate(Some(ProtocolObject::from_ref(&*proxy)));
                    UI_PROXIES.with(|p| p.borrow_mut().insert(tab, proxy));
                }
            })
            .map_err(|e| e.to_string())
    }

    /// WebKit downloads the address and hands the WKDownload to the page's navigation delegate as
    /// a navigation that became a download: wry's delegate (behind the proxy) then gives it the
    /// download delegate that asks Tauri where it goes and tells it how it went.
    fn download(&self, webview: &tauri::Webview, url: &str) -> Result<(), String> {
        let url = url.to_string();
        webview
            .with_webview(move |platform| unsafe {
                let Some(mtm) = MainThreadMarker::new() else {
                    return;
                };
                let web_view: &WKWebView = &*platform.inner().cast();
                let Some(address) = NSURL::URLWithString(&NSString::from_str(&url)) else {
                    return;
                };
                let request = NSURLRequest::requestWithURL(&address);
                let view = Retained::retain(web_view as *const WKWebView as *mut WKWebView)
                    .expect("the page's webview");
                let done = RcBlock::new(move |download: NonNull<WKDownload>| {
                    let Some(delegate) = view.navigationDelegate() else {
                        return;
                    };
                    let action = WKNavigationAction::new(mtm);
                    let _: () = msg_send![
                        &*delegate,
                        webView: &*view,
                        navigationAction: &*action,
                        didBecomeDownload: download.as_ref()
                    ];
                });
                web_view.startDownloadUsingRequest_completionHandler(&request, &done);
            })
            .map_err(|e| e.to_string())
    }

    /// WebKit's web archive of the page as it is now (Safari's Save As › Web Archive).
    fn save_page(&self, webview: &tauri::Webview, path: &Path, done: super::Saved) {
        let path = path.to_path_buf();
        let finish = super::once(done);
        let failed = finish.clone();
        let result = webview.with_webview(move |platform| unsafe {
            let web_view: &WKWebView = &*platform.inner().cast();
            let block = RcBlock::new(move |data: *mut NSData, error: *mut NSError| {
                let result = match data.as_ref() {
                    Some(data) if error.is_null() => {
                        std::fs::write(&path, data.to_vec()).map_err(|e| e.to_string())
                    }
                    _ => Err(describe(error)),
                };
                finish(result);
            });
            web_view.createWebArchiveDataWithCompletionHandler(&block);
        });
        if let Err(e) = result {
            failed(Err(e.to_string()));
        }
    }

    fn show_image(&self, webview: &tauri::Webview, tab: u32, url: &str) -> Result<(), String> {
        let js = crate::pagekit::image_event(url);
        webview
            .with_webview(move |platform| unsafe {
                let web_view: &WKWebView = &*platform.inner().cast();
                PROXIES.with(|p| {
                    if let Some(proxy) = p.borrow().get(&tab) {
                        proxy.show_image(web_view, &js);
                    }
                });
            })
            .map_err(|e| e.to_string())
    }

    fn hold(&self, shot: &crate::page_shot::Shot) -> Result<(), String> {
        shot::hold(shot)
    }

    fn picture(&self, shot: &crate::page_shot::Shot) -> Result<crate::page_shot::Picture, String> {
        crate::page_shot::stitch::<shot::Bitmap>(shot)
    }

    fn let_go(&self, webview: &tauri::Webview) {
        shot::let_go(webview);
    }

    fn load(
        &self,
        webview: &tauri::Webview,
        url: &url::Url,
        headers: &[(&str, &str)],
    ) -> Result<(), String> {
        if headers.is_empty() {
            return webview.navigate(url.clone()).map_err(|e| e.to_string());
        }
        let url = url.to_string();
        let headers: Vec<(String, String)> = headers
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
        webview
            .with_webview(move |platform| unsafe {
                let web_view: &WKWebView = &*platform.inner().cast();
                let Some(target) = NSURL::URLWithString(&NSString::from_str(&url)) else {
                    return;
                };
                let request = NSMutableURLRequest::requestWithURL(&target);
                for (name, value) in &headers {
                    request.setValue_forHTTPHeaderField(
                        Some(&NSString::from_str(value)),
                        &NSString::from_str(name),
                    );
                }
                let _ = web_view.loadRequest(&request);
            })
            .map_err(|e| e.to_string())
    }

    /// The app reads the copy and hands WebKit its bytes, with the file's address as the base: in
    /// the App Sandbox a web archive opened with `loadFileURL` shows nothing (sandbox e2e, 14
    /// December 2026), and the web process then needs no access to the file at all.
    fn open_file(&self, webview: &tauri::Webview, path: &Path) -> Result<(), String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let path = path.to_string_lossy().into_owned();
        webview
            .with_webview(move |platform| unsafe {
                let web_view: &WKWebView = &*platform.inner().cast();
                let file = NSURL::fileURLWithPath(&NSString::from_str(&path));
                let data = NSData::with_bytes(&bytes);
                let _ = web_view.loadData_MIMEType_characterEncodingName_baseURL(
                    &data,
                    &NSString::from_str(crate::offline::MIME),
                    &NSString::from_str("utf-8"),
                    &file,
                );
            })
            .map_err(|e| e.to_string())
    }

    fn load_html(
        &self,
        webview: &tauri::Webview,
        html: &str,
        base_url: &str,
    ) -> Result<(), String> {
        let (html, base) = (html.to_string(), base_url.to_string());
        webview
            .with_webview(move |platform| unsafe {
                let web_view: &WKWebView = &*platform.inner().cast();
                let base = NSURL::URLWithString(&NSString::from_str(&base));
                let _ =
                    web_view.loadHTMLString_baseURL(&NSString::from_str(&html), base.as_deref());
            })
            .map_err(|e| e.to_string())
    }

    fn forget(&self, tab: u32) {
        PROXIES.with(|p| p.borrow_mut().remove(&tab));
        UI_PROXIES.with(|p| p.borrow_mut().remove(&tab));
    }

    /// The first set of lists is in (a refresh keeps the old set serving until the new one is).
    fn ready(&self) -> bool {
        self.started.load(Ordering::SeqCst) && !self.lists.lock().unwrap().0.is_empty()
    }

    fn compiled(&self) -> usize {
        self.compiled.load(Ordering::SeqCst)
    }
}
