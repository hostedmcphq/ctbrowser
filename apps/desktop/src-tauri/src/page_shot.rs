//! Menu › Full-page screenshot (docs/superpowers/specs/2026-12-20-full-page-screenshot-design.md): the
//! whole page of a tab as one JPEG in Downloads. WebView2 takes such a picture by itself. WebKit's hold
//! only what is in view, so there the page is scrolled a screenful at a time and each goes to its place
//! in one bitmap (Android `PageShot`). The work has a thread of its own and asks the page through the
//! main one.
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use ct_core::api::capture;
use serde_json::Value;
use tauri::{AppHandle, Manager, PhysicalSize, Webview};

use crate::tabs::Tabs;

/// The most pixels of a picture; the e2e checks make it less.
pub static MAX_PIXELS: AtomicU64 = AtomicU64::new(80_000_000);
/// How long the page is scrolled through, so that what loads on scrolling is there.
const SCROLL_MS: u32 = 5_000;
const LONGEST: Duration = Duration::from_secs(40);
/// The white of a shutter (DESIGN.md §6), in the page where nothing can be put over it. It is gone before
/// the first picture.
#[cfg(any(not(target_os = "macos"), feature = "e2e"))]
pub const FLASH: &str = "(() => {
  window[Symbol.for('ct.flash')] = 1;
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) return 0;
  const white = document.documentElement.appendChild(document.createElement('div'));
  white.style.cssText = 'all:initial;position:fixed;inset:0;z-index:2147483647;background:#fff;pointer-events:none';
  white.animate([{ opacity: 0.85 }, { opacity: 0 }], { duration: 350, easing: 'ease-out', fill: 'forwards' });
  setTimeout(() => white.remove(), 350);
  return 1;
})()";

/// Images and CSS backgrounds still on their way anywhere on the page, which WebView2 draws at once.
/// Only what is shown counts: one in a closed menu or a folded part may never load (capture.js),
/// and asking for it would fetch what the page never did.
#[cfg(windows)]
const COMING: &str = r#"(() => {
  const shown = (e) => e.getClientRects().length > 0;
  const urls = new Set();
  for (const e of document.querySelectorAll('*'))
    if (shown(e))
      for (const [, url] of getComputedStyle(e).backgroundImage.matchAll(/url\("(.*?)"\)/g)) urls.add(url);
  const backgrounds = [...urls].map((url) => Object.assign(new Image(), { src: url }));
  return [...document.images].filter(shown).concat(backgrounds).filter((i) => !i.complete).length;
})()"#;

/// The picture on its way; one at a time.
static NOW: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

/// Writes the picture to its file.
type Write = Box<dyn FnOnce(&Path) -> Result<(), String>>;

/// The page as a picture: the page itself can go back to how it was before the file is written.
pub struct Picture {
    /// The end of the page is not in it.
    pub cut: bool,
    pub write: Write,
}

/// What the engine's part of a picture works with.
pub struct Shot {
    app: AppHandle,
    tab: u32,
    pub webview: Webview,
    size: PhysicalSize<u32>,
    until: Instant,
    cancelled: Arc<AtomicBool>,
}

/// The page's size in CSS pixels, with the window's view of it and the screen's pixels per CSS pixel.
pub struct Page {
    pub width: f64,
    pub height: f64,
    pub view_width: f64,
    pub view_height: f64,
    /// The view with its scroll bars.
    pub full_width: f64,
    pub full_height: f64,
    pub density: f64,
}

impl Shot {
    /// An error once the picture was cancelled or its page is no longer the one in view.
    pub fn check(&self) -> Result<(), String> {
        let tabs = self.app.state::<Tabs>();
        let here = tabs.is_active(self.tab)
            && tabs
                .tab(self.tab)
                .is_some_and(|t| !t.loading && t.problem.is_none() && !t.reader)
            && self.webview.size().is_ok_and(|s| s == self.size);
        match (self.cancelled.load(Ordering::SeqCst), here) {
            (true, _) => Err("cancelled".into()),
            (_, false) => Err("the page is gone".into()),
            _ if Instant::now() > self.until => Err("too slow".into()),
            _ => Ok(()),
        }
    }

    pub fn pause(&self, ms: u64) -> Result<(), String> {
        std::thread::sleep(Duration::from_millis(ms));
        self.check()
    }

    /// What `rx` brings; a webview that closed brings nothing.
    pub fn wait<T>(&self, rx: &mpsc::Receiver<T>) -> Result<T, String> {
        loop {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(answer) => return self.check().map(|()| answer),
                Err(mpsc::RecvTimeoutError::Timeout) => self.check()?,
                Err(e) => return Err(e.to_string()),
            }
        }
    }

    /// The value of the expression `js` in the page.
    pub fn ask(&self, js: String) -> Result<Value, String> {
        let (tx, rx) = mpsc::channel();
        crate::engine::ask(&self.webview, js, move |answer| {
            let _ = tx.send(answer);
        })?;
        serde_json::from_str(&self.wait(&rx)?).map_err(|e| e.to_string())
    }

    pub fn page(&self) -> Result<Page, String> {
        let js = "(r=>[r.clientWidth,r.scrollHeight,r.clientWidth,r.clientHeight,innerWidth,innerHeight])\
                  (document.scrollingElement||document.documentElement)";
        let answer: Vec<f64> =
            serde_json::from_value(self.ask(js.into())?).map_err(|e| e.to_string())?;
        let [
            width,
            height,
            view_width,
            view_height,
            full_width,
            full_height,
        ] = answer[..]
        else {
            return Err("no size".into());
        };
        Ok(Page {
            width,
            height: height.max(view_height),
            view_width,
            view_height,
            full_width,
            full_height,
            density: f64::from(self.size.width) / full_width.max(1.0),
        })
    }

    pub fn plan(
        &self,
        width: f64,
        height: f64,
        density: f64,
        side: f64,
    ) -> Result<capture::Plan, String> {
        let pixels = MAX_PIXELS.load(Ordering::SeqCst) as f64;
        let plan = capture::plan(width, height, density, pixels, side);
        match plan.width {
            0 => Err("nothing to draw".into()),
            _ => Ok(plan),
        }
    }
}

/// Menu › Full-page screenshot on tab `tab`. Not in incognito: the picture would stay after its tabs.
pub fn save(app: &AppHandle, tab: u32) {
    let Some(page) = app.state::<Tabs>().tab(tab).filter(can) else {
        return;
    };
    let (Some(dir), Some(webview)) = (
        crate::downloads::folder(app),
        app.get_webview(&crate::tabs::label(tab)),
    ) else {
        return;
    };
    let Ok(size) = webview.size() else { return };
    let cancelled = Arc::new(AtomicBool::new(false));
    {
        let mut now = NOW.lock().unwrap();
        if now.is_some() {
            return;
        }
        *now = Some(cancelled.clone());
    }
    let shot = Shot {
        app: app.clone(),
        tab,
        webview,
        size,
        until: Instant::now() + LONGEST,
        cancelled,
    };
    let profile = crate::tabs::profile_of(tab);
    let name = crate::offline::file_name(&page.title, &page.url, "jpg");
    crate::downloads::note(app, &profile, tab, 0, "taking", &name);
    std::thread::spawn(move || {
        let taken = take(&shot);
        put_back(&shot);
        *NOW.lock().unwrap() = None;
        if shot.cancelled.load(Ordering::SeqCst) {
            return;
        }
        let picture = match taken {
            Ok(picture) => picture,
            Err(e) => {
                eprintln!("{name}: {e}");
                return crate::downloads::note(&shot.app, &profile, tab, 0, "not-saved", &name);
            }
        };
        let path = crate::downloads::free_path(&dir, &name);
        let result = (picture.write)(&path);
        let kept = crate::downloads::Kept {
            tab,
            page,
            profile,
            path,
            mime: "image/jpeg",
            state: if picture.cut { "saved-cut" } else { "saved" },
        };
        crate::downloads::keep(&shot.app, kept, result);
    });
}

/// A web page that is there in full and not in incognito.
pub fn can(tab: &crate::tablist::TabInfo) -> bool {
    (tab.url.starts_with("http://") || tab.url.starts_with("https://"))
        && !tab.incognito
        && !tab.loading
        && !tab.reader
        && tab.problem.is_none()
}

/// The note's Cancel.
pub fn cancel() {
    if let Some(cancelled) = &*NOW.lock().unwrap() {
        cancelled.store(true, Ordering::SeqCst);
    }
}

#[cfg(feature = "e2e")]
pub fn running() -> bool {
    NOW.lock().unwrap().is_some()
}

fn take(shot: &Shot) -> Result<Picture, String> {
    let shell = shot.app.state::<crate::Shell>();
    shell.engine.hold(shot)?;
    // Another page can load between two looks at the tab; what the scripts left in this one tells
    // them apart: the flash's mark (a load in its pause), then the capture's.
    #[cfg(not(target_os = "macos"))]
    let flashed = {
        shot.ask(FLASH.into())?;
        shot.pause(400)?;
        "(Symbol.for('ct.flash') in window)"
    };
    #[cfg(target_os = "macos")]
    let flashed = "true";
    let ready = format!("{}({SCROLL_MS}, false)", capture::scripts().ready);
    let here = "(Symbol.for('ct.capture') in window)";
    let mut size = shot.ask(format!("{flashed} ? {ready} : null"))?;
    while size == "" {
        shot.pause(100)?;
        size = shot.ask(format!("{here} ? {ready} : null"))?;
    }
    if !size.is_string() {
        return Err("another page".into());
    }
    // Images still on their way are waited for (spec, Waiting), 3 s at most.
    #[cfg(windows)]
    for _ in 0..30 {
        if shot.ask(COMING.into())?.as_u64() == Some(0) {
            break;
        }
        shot.pause(100)?;
    }
    let picture = shell.engine.picture(shot)?;
    match shot.ask(here.into())? {
        Value::Bool(true) => Ok(picture),
        _ => Err("another page".into()),
    }
}

/// The page as it was: styles, then its place, then in view again.
fn put_back(shot: &Shot) {
    let capture::Scripts { ready, still } = capture::scripts();
    let _ = crate::engine::run(
        &shot.webview,
        format!("{still}(false, false, true);{ready}(0, true)"),
    );
    std::thread::sleep(Duration::from_millis(150));
    shot.app
        .state::<crate::Shell>()
        .engine
        .let_go(&shot.webview);
}

/// One bitmap that gets the screenfuls, for the engines whose pictures hold only what is in view.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub trait Sheet: Sized + 'static {
    /// What is in view.
    type View;
    fn new(width: u32, height: u32) -> Result<Self, String>;
    fn view(shot: &Shot) -> Result<Self::View, String>;
    /// Draws `view` at `top` from the left edge, `width` × `height` large, all in the sheet's pixels.
    fn add(&self, view: &Self::View, top: f64, width: f64, height: f64) -> Result<(), String>;
    /// The first `height` rows as a JPEG.
    fn save(&self, height: u32, path: &Path) -> Result<(), String>;
}

/// CSS pixels two screenfuls share, so that a scaled picture has no seam between them.
#[cfg(any(target_os = "macos", target_os = "linux"))]
const OVERLAP: f64 = 2.0;

/// The page from its top to its end; begun again when the script says so, which it does twice at most.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub fn stitch<S: Sheet>(shot: &Shot) -> Result<Picture, String> {
    // Tenths of a second left to wait for images, for all screenfuls together.
    let mut waits = 50;
    loop {
        if let Some(picture) = pass::<S>(shot, &mut waits)? {
            return Ok(picture);
        }
    }
}

/// `y` CSS pixels down the page, and time for what the page itself does about it: a bar that now stands
/// still, the next rows of a list.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn scroll(shot: &Shot, y: f64) -> Result<(), String> {
    // An expression without a value has no answer.
    shot.ask(format!(
        "(scrollTo({{ left: 0, top: {y}, behavior: 'instant' }}), 0)"
    ))?;
    shot.pause(80)
}

/// None when the picture is to be begun again.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn pass<S: Sheet>(shot: &Shot, waits: &mut u32) -> Result<Option<Picture>, String> {
    let still = capture::scripts().still;
    scroll(shot, 0.0)?; // its size may be another one further down
    let page = shot.page()?;
    // JPEG ends at 65,535.
    let plan = shot.plan(page.width, page.height, page.density, 65_000.0)?;
    let sheet = S::new(plan.width, plan.height)?;
    let end = if plan.cut {
        f64::from(plan.height) / plan.scale
    } else {
        page.height
    };
    let mut from = 0.0;
    loop {
        let last = from + page.view_height >= end;
        let whole = last && !plan.cut;
        // The last screenful ends where the page does.
        let y = if whole { end - page.view_height } else { from };
        scroll(shot, y)?;
        let top = loop {
            let answer = shot.ask(format!(
                "[{still}({}, {whole}, false), scrollY]",
                from == 0.0
            ))?;
            match answer[0].as_str() {
                Some("soon") => shot.pause(20)?,
                Some("wait") if *waits > 0 => {
                    *waits -= 1;
                    shot.pause(100)?;
                }
                Some("moved" | "longer") => return Ok(None),
                Some("") | None => return Err("another page".into()),
                _ => break answer[1].as_f64().unwrap_or(y),
            }
        };
        let view = S::view(shot)?;
        let scale = plan.scale;
        sheet.add(
            &view,
            top * scale,
            page.full_width * scale,
            page.full_height * scale,
        )?;
        if last {
            break;
        }
        from += page.view_height - OVERLAP;
    }
    // The page got shorter while it was taken: nothing is below its end.
    let height = match plan.cut {
        true => plan.height,
        false => ((shot.page()?.height * plan.scale) as u32).clamp(1, plan.height),
    };
    Ok(Some(Picture {
        cut: plan.cut,
        write: Box::new(move |path| sheet.save(height, path)),
    }))
}
