//! One page webview per tab, below the chrome (docs/decisions/2026-12-07-desktop-tauri.md §3).
//! A tab starts on about:blank, gets the engine's blocking, and only then navigates, so the first
//! page never loads without the filters.
use std::sync::{Arc, Mutex};

use tauri::webview::{PageLoadEvent, WebviewBuilder};
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, Url, WebviewUrl, Window};

use crate::engine::Engine;

pub const CHROME_H: f64 = 80.0;

pub struct Tabs {
    app: AppHandle,
    engine: Box<dyn Engine>,
    state: Mutex<State>,
    /// Called with (label, url) when a tab's page finished loading.
    pub on_loaded: Mutex<Option<Arc<dyn Fn(&str, &str) + Send + Sync>>>,
}

#[derive(Default)]
struct State {
    next: u32,
    labels: Vec<String>,
    active: Option<String>,
}

impl Tabs {
    pub fn new(app: AppHandle, engine: Box<dyn Engine>) -> Self {
        Tabs { app, engine, state: Mutex::default(), on_loaded: Mutex::new(None) }
    }

    fn window(&self) -> Window {
        self.app.get_window("main").expect("main window")
    }

    /// The page area: the window's inner size below the chrome, in logical px.
    fn page_area(&self) -> (f64, f64) {
        let w = self.window();
        let scale = w.scale_factor().unwrap_or(1.0);
        let size = w.inner_size().map(|s| s.to_logical::<f64>(scale)).unwrap_or(LogicalSize::new(1280.0, 800.0));
        (size.width, (size.height - CHROME_H).max(0.0))
    }

    /// A new tab showing `url`; it becomes the active one. Main thread only.
    pub fn open(&self, url: &str, incognito: bool) -> tauri::Result<String> {
        let target: Url = url.parse().map_err(|e: url::ParseError| tauri::Error::Anyhow(e.into()))?;
        let label = {
            let mut s = self.state.lock().unwrap();
            s.next += 1;
            format!("tab-{}", s.next)
        };
        let (w, h) = self.page_area();
        let loaded = self.on_loaded.lock().unwrap().clone();
        let tab = label.clone();
        let builder = WebviewBuilder::new(&label, WebviewUrl::External("about:blank".parse().unwrap()))
            .incognito(incognito)
            .on_page_load(move |_, payload| {
                if payload.event() == PageLoadEvent::Finished && payload.url().scheme() != "about" {
                    if let Some(f) = &loaded {
                        f(&tab, payload.url().as_str());
                    }
                }
            });
        let webview = self.window().add_child(builder, LogicalPosition::new(0.0, CHROME_H), LogicalSize::new(w, h))?;
        if let Err(e) = self.engine.install(&webview) {
            eprintln!("engine install failed for {label}: {e}");
        }
        webview.navigate(target)?;
        self.state.lock().unwrap().labels.push(label.clone());
        self.activate(&label);
        Ok(label)
    }

    /// Shows `label` and hides the other tabs.
    pub fn activate(&self, label: &str) {
        let mut s = self.state.lock().unwrap();
        if !s.labels.iter().any(|l| l == label) {
            return;
        }
        for l in &s.labels {
            if let Some(wv) = self.app.get_webview(l) {
                let _ = if l == label { wv.show() } else { wv.hide() };
            }
        }
        s.active = Some(label.to_string());
    }

    /// Closes `label`; the tab before it (or the first one) becomes active.
    pub fn close(&self, label: &str) {
        let next = {
            let mut s = self.state.lock().unwrap();
            let Some(i) = s.labels.iter().position(|l| l == label) else { return };
            s.labels.remove(i);
            if s.active.as_deref() == Some(label) {
                s.active = None;
                s.labels.get(i.saturating_sub(1)).cloned()
            } else {
                None
            }
        };
        if let Some(wv) = self.app.get_webview(label) {
            let _ = wv.close();
        }
        if let Some(n) = next {
            self.activate(&n);
        }
    }

    pub fn engine_ready(&self) -> bool {
        self.engine.ready()
    }

    pub fn labels(&self) -> Vec<String> {
        self.state.lock().unwrap().labels.clone()
    }

    /// After a resize: the chrome keeps its height, the tabs take the rest.
    pub fn relayout(&self) {
        let (w, h) = self.page_area();
        if let Some(chrome) = self.app.get_webview("chrome") {
            let _ = chrome.set_size(LogicalSize::new(w, CHROME_H));
        }
        for l in self.labels() {
            if let Some(wv) = self.app.get_webview(&l) {
                let _ = wv.set_position(LogicalPosition::new(0.0, CHROME_H));
                let _ = wv.set_size(LogicalSize::new(w, h));
            }
        }
    }
}
